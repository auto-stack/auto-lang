//! Standalone surface scanner for stdlib `.at` layers, `use` statements,
//! and static Rust/C assembly call verification (PLAN-1319).
//!
//! Replaces direct legacy `Parser`/`Lexer`/`ast` usage inside
//! `auto-stdlib-assembly` with zero dependency on `auto-lang-core` or `auto-ast`.

use std::collections::{BTreeMap, HashSet};

use auto_diagnostics::error::{AutoError, AutoResult};

use super::model::{
    fnv1a64, LayerInventory, LayerKind, LogicalSignature, ParseStatus, SymbolEntry, SymbolKind,
    VerificationLevel,
};

#[derive(Debug, Clone, PartialEq)]
pub struct UseStatement {
    pub module: String,
    pub items: Vec<String>,
    pub is_wildcard: bool,
    pub alias: Option<String>,
    pub is_c_import: bool,
    pub c_header: Option<String>,
    pub is_rust_import: bool,
    pub is_python_import: bool,
    pub is_pub: bool,
}

impl UseStatement {
    pub fn new(module: impl Into<String>) -> Self {
        Self {
            module: module.into(),
            items: Vec::new(),
            is_wildcard: false,
            alias: None,
            is_c_import: false,
            c_header: None,
            is_rust_import: false,
            is_python_import: false,
            is_pub: false,
        }
    }

    pub fn wildcard(module: impl Into<String>) -> Self {
        Self {
            is_wildcard: true,
            ..Self::new(module)
        }
    }

    pub fn with_items(module: impl Into<String>, items: Vec<String>) -> Self {
        Self {
            items,
            ..Self::new(module)
        }
    }

    pub fn c_import(header: impl Into<String>) -> Self {
        Self {
            is_c_import: true,
            c_header: Some(header.into()),
            ..Self::new("")
        }
    }

    pub fn rust_import(module: impl Into<String>, items: Vec<String>) -> Self {
        Self {
            items,
            is_rust_import: true,
            ..Self::new(module)
        }
    }

    pub fn python_import(module: impl Into<String>, items: Vec<String>) -> Self {
        Self {
            items,
            is_python_import: true,
            ..Self::new(module)
        }
    }
}

/// Extract physical lines whose tokens do not live solely inside multi-line
/// strings/comments (faithful port of `dependency_scan::code_lines`).
fn code_lines(source: &str) -> Vec<&str> {
    #[derive(Clone, Copy)]
    enum State {
        Code,
        LineComment,
        BlockComment,
        Quoted(u8, bool),
    }
    let bytes = source.as_bytes();
    let mut state = State::Code;
    let mut first = None;
    let mut occupied = false;
    let mut lines = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'\n' {
            if let Some(start) = first.take() {
                lines.push(&source[start..i]);
            }
            occupied = matches!(state, State::Quoted(..));
            if matches!(state, State::LineComment) {
                state = State::Code;
            }
            i += 1;
            continue;
        }
        match state {
            State::LineComment => {
                i += 1;
            }
            State::BlockComment => {
                if bytes[i..].starts_with(b"*/") {
                    state = State::Code;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            State::Quoted(quote, triple) => {
                if b == b'\\' && quote != b'`' {
                    if bytes.get(i + 1) == Some(&b'\n') {
                        i += 1;
                    } else {
                        i = (i + 2).min(bytes.len());
                    }
                } else if b == quote && (!triple || bytes[i..].starts_with(b"\"\"\"")) {
                    if triple {
                        while bytes.get(i) == Some(&b'"') {
                            i += 1;
                        }
                    } else {
                        i += 1;
                    }
                    state = State::Code;
                } else {
                    i += 1;
                }
            }
            State::Code => {
                if bytes[i..].starts_with(b"//") {
                    state = State::LineComment;
                    i += 2;
                } else if bytes[i..].starts_with(b"/*") {
                    state = State::BlockComment;
                    i += 2;
                } else if b == b'"' {
                    let triple = bytes[i..].starts_with(b"\"\"\"");
                    if first.is_none() && !occupied {
                        first = Some(i);
                    }
                    state = State::Quoted(b'"', triple);
                    i += if triple { 3 } else { 1 };
                } else if b == b'\'' || b == b'`' {
                    if first.is_none() && !occupied {
                        first = Some(i);
                    }
                    state = State::Quoted(b, false);
                    i += 1;
                } else {
                    if !matches!(b, b' ' | b'\t' | b'\r') && first.is_none() && !occupied {
                        first = Some(i);
                    }
                    i += 1;
                }
            }
        }
    }
    if let Some(start) = first {
        lines.push(&source[start..]);
    }
    lines
}

pub fn scan_uses(source: &str) -> Vec<UseStatement> {
    let mut statements = Vec::new();
    let mut seen_modules = HashSet::new();

    for line in code_lines(source) {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("//") || trimmed.starts_with('#') {
            continue;
        }
        if let Some(rest) = trimmed.strip_prefix("use ") {
            if let Some(stmt) = parse_use_line(rest) {
                if seen_modules.insert(stmt.module.clone()) {
                    statements.push(stmt);
                }
            }
        } else if let Some(rest) = trimmed.strip_prefix("use.") {
            if let Some(stmt) = parse_use_line(&format!(".{rest}")) {
                if seen_modules.insert(stmt.module.clone()) {
                    statements.push(stmt);
                }
            }
        }
    }

    statements
}

fn parse_use_line(line: &str) -> Option<UseStatement> {
    let line = line.trim();
    let line = line.split("//").next().unwrap_or(line).trim();
    if line.is_empty() {
        return None;
    }

    if line.starts_with(".rs ") || line.starts_with(".rs\t") {
        return parse_rust_import(line[3..].trim());
    }
    if line.starts_with(".rust ") || line.starts_with(".rust\t") {
        return parse_rust_import(line[5..].trim());
    }
    if line.starts_with(".py ") || line.starts_with(".py\t") {
        return parse_python_import(line[3..].trim());
    }
    if line.starts_with("c ") || line.starts_with("c<") {
        let header_part = if line.starts_with("c ") {
            line[2..].trim()
        } else {
            line[1..].trim()
        };
        if header_part.starts_with('<') && header_part.contains('>') {
            let end = header_part.find('>')?;
            return Some(UseStatement::c_import(&header_part[1..end]));
        }
        return None;
    }
    if line.starts_with(".c ") || line.starts_with(".c\t") {
        let rest = line[2..].trim();
        if rest.is_empty() {
            return None;
        }
        if rest.starts_with('<') && rest.contains('>') {
            let end = rest.find('>')?;
            return Some(UseStatement::c_import(&rest[1..end]));
        }
        return Some(UseStatement::c_import(rest.trim_matches('"')));
    }

    let (line, is_pub) = if let Some(rest) = line.strip_prefix("pub ") {
        (rest, true)
    } else {
        (line, false)
    };

    let (module_part, alias) = if let Some(as_pos) = line.find(" as ") {
        (
            line[..as_pos].trim(),
            Some(line[as_pos + 4..].trim().to_string()),
        )
    } else {
        (line, None)
    };

    if let Some(colon_pos) = module_part.find(':') {
        let module = module_part[..colon_pos].trim();
        let items: Vec<String> = module_part[colon_pos + 1..]
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        if items.len() == 1 && items[0] == "*" {
            return Some(UseStatement {
                module: module.to_string(),
                items: Vec::new(),
                is_wildcard: true,
                alias,
                is_c_import: false,
                c_header: None,
                is_rust_import: false,
                is_python_import: false,
                is_pub,
            });
        }
        return Some(UseStatement {
            module: module.to_string(),
            items,
            is_wildcard: false,
            alias,
            is_c_import: false,
            c_header: None,
            is_rust_import: false,
            is_python_import: false,
            is_pub,
        });
    }

    if let Some(module) = module_part.strip_suffix(".*") {
        return Some(UseStatement {
            module: module.to_string(),
            items: Vec::new(),
            is_wildcard: true,
            alias,
            is_c_import: false,
            c_header: None,
            is_rust_import: false,
            is_python_import: false,
            is_pub,
        });
    }

    Some(UseStatement {
        module: module_part.to_string(),
        items: Vec::new(),
        is_wildcard: false,
        alias,
        is_c_import: false,
        c_header: None,
        is_rust_import: false,
        is_python_import: false,
        is_pub,
    })
}

fn parse_rust_import(line: &str) -> Option<UseStatement> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    let (module_part, items) = if let Some(brace_start) = line.find('{') {
        let module = line[..brace_start].trim();
        let rest = &line[brace_start + 1..];
        let items_str = rest.find('}').map(|e| &rest[..e]).unwrap_or(rest);
        let items = items_str
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        (module.trim_end_matches(':').trim(), items)
    } else {
        (line, Vec::new())
    };
    Some(UseStatement::rust_import(
        module_part.trim_end_matches(':').trim(),
        items,
    ))
}

fn parse_python_import(line: &str) -> Option<UseStatement> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    let (module_part, items) = if let Some(colon_pos) = line.find(':') {
        let items = line[colon_pos + 1..]
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        (line[..colon_pos].trim(), items)
    } else {
        (line, Vec::new())
    };
    Some(UseStatement::python_import(module_part, items))
}

// ============================================================================
// Surface tokenizer + stdlib layer inventory parser
// ============================================================================

#[derive(Debug, Clone, PartialEq, Eq)]
enum TokKind {
    Ident,
    Str,
    Arrow,
    DoubleColon,
    Punct(char),
    Other,
}

#[derive(Debug, Clone)]
struct Tok {
    kind: TokKind,
    text: String,
    line: usize,
    start: usize,
    end: usize,
}

fn tokenize(src: &str) -> Result<Vec<Tok>, String> {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let mut line = 1usize;
    let mut out = Vec::new();

    while i < len {
        let b = bytes[i];
        if matches!(b, b' ' | b'\t' | b'\r') {
            i += 1;
            continue;
        }
        if b == b'\n' {
            line += 1;
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'*' {
            i += 2;
            let mut closed = false;
            while i + 1 < len {
                if bytes[i] == b'\n' {
                    line += 1;
                }
                if bytes[i] == b'*' && bytes[i + 1] == b'/' {
                    i += 2;
                    closed = true;
                    break;
                }
                i += 1;
            }
            if !closed {
                return Err(format!("line {line}: unclosed block comment"));
            }
            continue;
        }
        if b == b'"' || b == b'`' || b == b'\'' {
            let quote = b;
            let triple = quote == b'"' && bytes[i..].starts_with(b"\"\"\"");
            let start = i;
            let start_line = line;
            i += if triple { 3 } else { 1 };
            let mut closed = false;
            while i < len {
                let c = bytes[i];
                if c == b'\\' && quote != b'`' {
                    if i + 1 < len {
                        if bytes[i + 1] == b'\n' {
                            line += 1;
                        }
                        i += 2;
                        continue;
                    }
                    break;
                }
                if c == b'\n' {
                    if quote == b'\'' {
                        break;
                    }
                    line += 1;
                }
                if c == quote && (!triple || bytes[i..].starts_with(b"\"\"\"")) {
                    if triple {
                        while i < len && bytes[i] == b'"' {
                            i += 1;
                        }
                    } else {
                        i += 1;
                    }
                    closed = true;
                    break;
                }
                i += 1;
            }
            if !closed {
                return Err(format!("line {start_line}: unclosed literal"));
            }
            out.push(Tok {
                kind: TokKind::Str,
                text: src[start..i].to_string(),
                line: start_line,
                start,
                end: i,
            });
            continue;
        }
        if b == b'-' && i + 1 < len && bytes[i + 1] == b'>' {
            out.push(Tok {
                kind: TokKind::Arrow,
                text: "->".to_string(),
                line,
                start: i,
                end: i + 2,
            });
            i += 2;
            continue;
        }
        if b == b':' && i + 1 < len && bytes[i + 1] == b':' {
            out.push(Tok {
                kind: TokKind::DoubleColon,
                text: "::".to_string(),
                line,
                start: i,
                end: i + 2,
            });
            i += 2;
            continue;
        }
        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            i += 1;
            while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            out.push(Tok {
                kind: TokKind::Ident,
                text: src[start..i].to_string(),
                line,
                start,
                end: i,
            });
            continue;
        }
        if b.is_ascii_digit() {
            let start = i;
            i += 1;
            while i < len
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'.')
            {
                if bytes[i] == b'.' && (i + 1 >= len || !bytes[i + 1].is_ascii_digit()) {
                    break;
                }
                i += 1;
            }
            out.push(Tok {
                kind: TokKind::Other,
                text: src[start..i].to_string(),
                line,
                start,
                end: i,
            });
            continue;
        }
        let ch = src[i..].chars().next().ok_or("unexpected UTF-8 boundary")?;
        let clen = ch.len_utf8();
        let kind = if "{}()[]:,;=?~!*.<>&@#".contains(ch) {
            TokKind::Punct(ch)
        } else {
            TokKind::Other
        };
        out.push(Tok {
            kind,
            text: src[i..i + clen].to_string(),
            line,
            start: i,
            end: i + clen,
        });
        i += clen;
    }

    Ok(out)
}

#[derive(Default)]
struct ParsedAttrs {
    is_pub: bool,
    has_vm: bool,
    raw_attrs: Vec<String>,
}

struct SurfaceParser<'a> {
    src: &'a str,
    tokens: &'a [Tok],
    pos: usize,
}

impl<'a> SurfaceParser<'a> {
    fn peek(&self) -> Option<&'a Tok> {
        self.tokens.get(self.pos)
    }

    fn peek_n(&self, offset: usize) -> Option<&'a Tok> {
        self.tokens.get(self.pos + offset)
    }

    fn advance(&mut self) -> Option<&'a Tok> {
        let tok = self.tokens.get(self.pos)?;
        self.pos += 1;
        Some(tok)
    }

    fn is_punct(&self, ch: char) -> bool {
        matches!(self.peek().map(|t| &t.kind), Some(TokKind::Punct(c)) if *c == ch)
    }

    fn is_ident(&self, kw: &str) -> bool {
        matches!(self.peek().map(|t| (&t.kind, t.text.as_str())), Some((TokKind::Ident, s)) if s == kw)
    }

    fn expect_punct(&mut self, ch: char) -> Result<&'a Tok, String> {
        let Some(tok) = self.peek() else {
            return Err(format!("expected `{ch}`, found EOF"));
        };
        if matches!(tok.kind, TokKind::Punct(c) if c == ch) {
            self.pos += 1;
            Ok(tok)
        } else {
            Err(format!("line {}: expected `{ch}`, found `{}`", tok.line, tok.text))
        }
    }

    fn expect_ident(&mut self, label: &str) -> Result<&'a Tok, String> {
        let Some(tok) = self.peek() else {
            return Err(format!("expected {label}, found EOF"));
        };
        if tok.kind == TokKind::Ident {
            self.pos += 1;
            Ok(tok)
        } else {
            Err(format!("line {}: expected {label}, found `{}`", tok.line, tok.text))
        }
    }

    fn parse_attrs(&mut self, out: &mut ParsedAttrs) -> Result<(), String> {
        while self.is_punct('#') {
            if !matches!(self.peek_n(1).map(|t| &t.kind), Some(TokKind::Punct('['))) {
                // `#is ...` conditional directive: skip header + block if present.
                self.advance();
                self.skip_directive()?;
                continue;
            }
            let hash = self.advance().unwrap();
            let line = hash.line;
            self.expect_punct('[')?;
            let inner_start = self
                .peek()
                .map(|t| t.start)
                .ok_or_else(|| format!("line {line}: unclosed `#[`"))?;
            let mut depth = 1usize;
            let mut inner_end = inner_start;
            while let Some(tok) = self.advance() {
                if tok.kind == TokKind::Punct('[') {
                    depth += 1;
                } else if tok.kind == TokKind::Punct(']') {
                    depth -= 1;
                    if depth == 0 {
                        inner_end = tok.start;
                        break;
                    }
                }
            }
            if depth != 0 {
                return Err(format!("line {line}: unclosed `#[`"));
            }
            let raw = self.src[inner_start..inner_end].trim();
            for item in split_top_commas(raw) {
                let item = item.trim();
                if item.is_empty() {
                    continue;
                }
                let head = item.split('(').next().unwrap_or(item).trim();
                match head {
                    "pub" => out.is_pub = true,
                    "vm" => out.has_vm = true,
                    "derive" | "serde" | "tokio" | "allow" | "cfg" => {
                        out.raw_attrs.push(item.to_string());
                    }
                    _ => {}
                }
            }
        }
        Ok(())
    }

    fn skip_directive(&mut self) -> Result<(), String> {
        let Some(first) = self.peek() else {
            return Ok(());
        };
        let mut line = first.line;
        while let Some(tok) = self.peek() {
            if tok.line > line {
                break;
            }
            match tok.kind {
                TokKind::Punct('{') => {
                    self.skip_balanced('{', '}')?;
                    break;
                }
                TokKind::Punct(';') => {
                    self.advance();
                    break;
                }
                _ => {
                    line = tok.line;
                    self.advance();
                }
            }
        }
        Ok(())
    }

    fn skip_fn_body(&mut self) -> Result<(usize, usize), String> {
        let open_tok = self.expect_punct('{')?;
        let open_end = open_tok.end;
        let line = open_tok.line;
        let mut depth = 1usize;
        while let Some(tok) = self.advance() {
            if tok.kind == TokKind::Punct('=')
                && self
                    .peek()
                    .is_some_and(|next| next.kind == TokKind::Punct('>') && tok.end == next.start)
            {
                return Err(format!(
                    "line {}: unexpected `=>` inside function body",
                    tok.line
                ));
            }
            if tok.kind == TokKind::Punct('{') {
                depth += 1;
            } else if tok.kind == TokKind::Punct('}') {
                depth -= 1;
                if depth == 0 {
                    return Ok((open_end, tok.start));
                }
            }
        }
        Err(format!("line {line}: unclosed `{{`"))
    }

    fn skip_balanced(&mut self, open: char, close: char) -> Result<(usize, usize), String> {
        let open_tok = self.expect_punct(open)?;
        let open_end = open_tok.end;
        let line = open_tok.line;
        let mut depth = 1usize;
        while let Some(tok) = self.advance() {
            if tok.kind == TokKind::Punct(open) {
                depth += 1;
            } else if tok.kind == TokKind::Punct(close) {
                depth -= 1;
                if depth == 0 {
                    return Ok((open_end, tok.start));
                }
            }
        }
        Err(format!("line {line}: unclosed `{open}`"))
    }

    fn parse_generic_names(&mut self) -> Result<Vec<String>, String> {
        let (open, close) = if self.is_punct('<') {
            ('<', '>')
        } else if self.is_punct('[') {
            ('[', ']')
        } else {
            return Ok(Vec::new());
        };
        let line = self.advance().unwrap().line;
        let mut names = Vec::new();
        let mut depth = 1usize;
        let mut expect_name = true;
        while let Some(tok) = self.advance() {
            match &tok.kind {
                TokKind::Punct(c) if *c == open => depth += 1,
                TokKind::Punct(c) if *c == close => {
                    depth -= 1;
                    if depth == 0 {
                        return Ok(names);
                    }
                }
                TokKind::Punct(',') if depth == 1 => {
                    expect_name = true;
                }
                TokKind::Ident if depth == 1 && expect_name => {
                    names.push(tok.text.clone());
                    expect_name = false;
                }
                _ => {}
            }
        }
        Err(format!("line {line}: unclosed `{open}` in generic parameters"))
    }

    fn parse_layer(&mut self) -> Result<Vec<SymbolEntry>, String> {
        let mut symbols = Vec::new();
        while let Some(tok) = self.peek() {
            if self.is_punct(';') {
                self.advance();
                continue;
            }
            if matches!(tok.kind, TokKind::Punct('}') | TokKind::Punct(')') | TokKind::Punct(']')) {
                return Err(format!(
                    "line {}: unexpected delimiter `{}`",
                    tok.line, tok.text
                ));
            }
            let mut attrs = ParsedAttrs::default();
            self.parse_attrs(&mut attrs)?;
            if self.peek().is_none() {
                break;
            }
            if self.is_ident("pub") {
                attrs.is_pub = true;
                self.advance();
            }
            let mut is_static = false;
            if self.is_ident("static") {
                is_static = true;
                self.advance();
            }
            if self.is_ident("fn") {
                if let Some(entry) = self.parse_fn(attrs, is_static, None)? {
                    symbols.push(entry);
                }
                continue;
            }
            if self.is_ident("c") && matches!(self.peek_n(1).map(|t| t.text.as_str()), Some("fn" | "type"))
            {
                self.advance();
                if self.is_ident("fn") {
                    if let Some(entry) = self.parse_fn(attrs, is_static, None)? {
                        symbols.push(entry);
                    }
                    continue;
                }
            }
            if self.is_ident("type") {
                self.parse_type_decl(attrs, &mut symbols)?;
                continue;
            }
            if self.is_ident("enum") {
                self.parse_enum_decl(attrs, &mut symbols)?;
                continue;
            }
            if self.is_ident("ext") {
                self.parse_ext_decl(&mut symbols)?;
                continue;
            }
            if self.is_ident("spec") {
                self.parse_spec_decl(attrs, &mut symbols)?;
                continue;
            }
            if self.is_ident("alias") {
                self.parse_alias_decl(&mut symbols)?;
                continue;
            }
            self.skip_line_stmt()?;
        }
        Ok(symbols)
    }

    fn skip_line_stmt(&mut self) -> Result<(), String> {
        let Some(first) = self.peek() else {
            return Ok(());
        };
        let mut line = first.line;
        while let Some(tok) = self.peek() {
            if tok.line > line {
                break;
            }
            match tok.kind {
                TokKind::Punct(';') => {
                    self.advance();
                    break;
                }
                TokKind::Punct('{') => {
                    self.skip_balanced('{', '}')?;
                    line = self
                        .tokens
                        .get(self.pos.saturating_sub(1))
                        .map(|t| t.line)
                        .unwrap_or(line);
                }
                TokKind::Punct('(') => {
                    self.skip_balanced('(', ')')?;
                    line = self
                        .tokens
                        .get(self.pos.saturating_sub(1))
                        .map(|t| t.line)
                        .unwrap_or(line);
                }
                TokKind::Punct('[') => {
                    self.skip_balanced('[', ']')?;
                    line = self
                        .tokens
                        .get(self.pos.saturating_sub(1))
                        .map(|t| t.line)
                        .unwrap_or(line);
                }
                _ => {
                    line = tok.line;
                    self.advance();
                }
            }
        }
        Ok(())
    }

    fn parse_alias_decl(&mut self, symbols: &mut Vec<SymbolEntry>) -> Result<(), String> {
        self.expect_ident("alias")?;
        let name = self.expect_ident("alias name")?.text.clone();
        if self.is_punct('=') {
            self.advance();
        }
        let target = self.parse_type_expr()?;
        if self.is_punct(';') {
            self.advance();
        }
        symbols.push(SymbolEntry {
            name,
            kind: SymbolKind::Alias,
            is_pub: false,
            is_vm_decl: false,
            arity: 0,
            signature: Some(LogicalSignature {
                parameters: Vec::new(),
                parameter_modes: Vec::new(),
                returns: target,
                is_static: false,
                has_self: false,
                generics: Vec::new(),
                attributes: Vec::new(),
            }),
            has_body: false,
            source_span: None,
            verification: VerificationLevel::Declared,
        });
        Ok(())
    }

    fn parse_enum_decl(
        &mut self,
        attrs: ParsedAttrs,
        symbols: &mut Vec<SymbolEntry>,
    ) -> Result<(), String> {
        self.expect_ident("enum")?;
        let name = self.expect_ident("enum name")?.text.clone();
        let _ = self.parse_generic_names()?;
        symbols.push(SymbolEntry {
            name: name.clone(),
            kind: SymbolKind::Type,
            is_pub: attrs.is_pub,
            is_vm_decl: false,
            arity: 0,
            signature: None,
            has_body: false,
            source_span: None,
            verification: VerificationLevel::Declared,
        });
        if self.is_punct('{') {
            self.parse_member_block(Some(&name), false, symbols)?;
        }
        Ok(())
    }

    fn parse_ext_decl(&mut self, symbols: &mut Vec<SymbolEntry>) -> Result<(), String> {
        self.expect_ident("ext")?;
        let mut target = self.expect_ident("ext target")?.text.clone();
        while self.is_punct('.') {
            self.advance();
            let seg = self.expect_ident("ext target segment")?;
            target.push('.');
            target.push_str(&seg.text);
        }
        let _ = self.parse_generic_names()?;
        if self.is_punct('{') {
            self.parse_member_block(Some(&target), false, symbols)?;
        }
        Ok(())
    }

    fn parse_spec_decl(
        &mut self,
        attrs: ParsedAttrs,
        symbols: &mut Vec<SymbolEntry>,
    ) -> Result<(), String> {
        self.expect_ident("spec")?;
        let name = self.expect_ident("spec name")?.text.clone();
        let _ = self.parse_generic_names()?;
        symbols.push(SymbolEntry {
            name: name.clone(),
            kind: SymbolKind::Spec,
            is_pub: attrs.is_pub,
            is_vm_decl: false,
            arity: 0,
            signature: None,
            has_body: false,
            source_span: None,
            verification: VerificationLevel::Declared,
        });
        if self.is_punct('{') {
            self.parse_member_block(Some(&name), true, symbols)?;
        }
        Ok(())
    }

    fn parse_type_decl(
        &mut self,
        attrs: ParsedAttrs,
        symbols: &mut Vec<SymbolEntry>,
    ) -> Result<(), String> {
        self.expect_ident("type")?;
        let name = self.expect_ident("type name")?.text.clone();
        let _ = self.parse_generic_names()?;

        // `type Alias = TargetType` (vs `type Record = { ... }`)
        if self.is_punct('=') {
            self.advance();
            if !self.is_punct('{') {
                let target = self.parse_type_expr()?;
                if self.is_punct(';') {
                    self.advance();
                }
                symbols.push(SymbolEntry {
                    name,
                    kind: SymbolKind::Alias,
                    is_pub: false,
                    is_vm_decl: false,
                    arity: 0,
                    signature: Some(LogicalSignature {
                        parameters: Vec::new(),
                        parameter_modes: Vec::new(),
                        returns: target,
                        is_static: false,
                        has_self: false,
                        generics: Vec::new(),
                        attributes: Vec::new(),
                    }),
                    has_body: false,
                    source_span: None,
                    verification: VerificationLevel::Declared,
                });
                return Ok(());
            }
        }

        // Optional trait conformance (`is Spec1, Spec2` / `as Alias` before `{`)
        while !self.is_punct('{') && !self.is_punct(';') {
            let Some(tok) = self.peek() else {
                break;
            };
            if tok.kind == TokKind::Ident
                && matches!(
                    tok.text.as_str(),
                    "fn" | "type" | "enum" | "ext" | "spec" | "pub" | "use" | "alias"
                )
            {
                break;
            }
            if self.is_punct('#') {
                break;
            }
            // Forward opaque `type Server` (no `{` on the same declaration)
            if self.is_punct('<') {
                let _ = self.skip_balanced('<', '>');
                continue;
            }
            if tok.text == "is" || tok.text == "has" {
                self.advance();
                continue;
            }
            if tok.kind == TokKind::Ident || tok.kind == TokKind::Punct(',') {
                self.advance();
                continue;
            }
            break;
        }

        symbols.push(SymbolEntry {
            name: name.clone(),
            kind: SymbolKind::Type,
            is_pub: attrs.is_pub,
            is_vm_decl: false,
            arity: 0,
            signature: None,
            has_body: false,
            source_span: None,
            verification: VerificationLevel::Declared,
        });
        if self.is_punct('{') {
            self.parse_type_body(&name, attrs.is_pub, symbols)?;
        }
        Ok(())
    }

    fn parse_type_body(
        &mut self,
        type_name: &str,
        type_is_pub: bool,
        symbols: &mut Vec<SymbolEntry>,
    ) -> Result<(), String> {
        let open_line = self.expect_punct('{')?.line;
        loop {
            while self.is_punct(',') || self.is_punct(';') {
                self.advance();
            }
            if self.is_punct('}') {
                self.advance();
                return Ok(());
            }
            if self.peek().is_none() {
                return Err(format!("line {open_line}: unclosed `{type_name}` body"));
            }
            let mut attrs = ParsedAttrs::default();
            self.parse_attrs(&mut attrs)?;
            if self.is_punct('}') {
                self.advance();
                return Ok(());
            }
            if self.is_ident("pub") {
                attrs.is_pub = true;
                self.advance();
            }
            let mut is_static = false;
            if self.is_ident("static") {
                is_static = true;
                self.advance();
            }
            if self.is_ident("mut") && matches!(self.peek_n(1).map(|t| t.text.as_str()), Some("fn")) {
                self.advance();
            }
            if self.is_ident("fn") {
                if let Some(entry) = self.parse_fn(attrs, is_static, Some(type_name))? {
                    symbols.push(entry);
                }
                continue;
            }
            if self.is_ident("has") || self.is_ident("is") {
                self.skip_line_stmt()?;
                continue;
            }
            let Some(tok) = self.peek() else {
                return Err(format!("line {open_line}: unclosed `{type_name}` body"));
            };
            if tok.kind != TokKind::Ident {
                return Err(format!(
                    "line {}: unexpected token `{}` inside type `{type_name}`",
                    tok.line, tok.text
                ));
            }
            let field_name = self.advance().unwrap().text.clone();
            if self.is_punct(':') {
                self.advance();
            }
            let ty = self.parse_type_expr()?;
            let mut has_default = false;
            if self.is_punct('=') {
                self.advance();
                has_default = true;
                self.skip_member_default()?;
            }
            symbols.push(SymbolEntry {
                name: format!("{type_name}.{field_name}"),
                kind: SymbolKind::Field,
                is_pub: type_is_pub || attrs.is_pub,
                is_vm_decl: false,
                arity: 0,
                signature: Some(LogicalSignature {
                    parameters: Vec::new(),
                    parameter_modes: Vec::new(),
                    returns: ty,
                    is_static: false,
                    has_self: false,
                    generics: Vec::new(),
                    attributes: attrs.raw_attrs,
                }),
                has_body: has_default,
                source_span: None,
                verification: VerificationLevel::Declared,
            });
        }
    }

    fn parse_member_block(
        &mut self,
        owner: Option<&str>,
        is_spec: bool,
        symbols: &mut Vec<SymbolEntry>,
    ) -> Result<(), String> {
        let open_line = self.expect_punct('{')?.line;
        loop {
            while self.is_punct(',') || self.is_punct(';') {
                self.advance();
            }
            if self.is_punct('}') {
                self.advance();
                return Ok(());
            }
            if self.peek().is_none() {
                return Err(format!("line {open_line}: unclosed block"));
            }
            let mut attrs = ParsedAttrs::default();
            self.parse_attrs(&mut attrs)?;
            if self.is_punct('}') {
                self.advance();
                return Ok(());
            }
            if self.is_ident("pub") {
                attrs.is_pub = true;
                self.advance();
            }
            let mut is_static = false;
            if self.is_ident("static") {
                is_static = true;
                self.advance();
            }
            if self.is_ident("mut") && matches!(self.peek_n(1).map(|t| t.text.as_str()), Some("fn")) {
                self.advance();
            }
            if self.is_ident("fn") {
                if let Some(mut entry) = self.parse_fn(attrs, is_static, owner)? {
                    if is_spec {
                        entry.kind = SymbolKind::Method;
                        if let Some(sig) = entry.signature.as_mut() {
                            sig.generics.clear();
                            sig.attributes.clear();
                            sig.is_static = false;
                            sig.has_self = true;
                        }
                    }
                    symbols.push(entry);
                }
                continue;
            }
            self.skip_member_item()?;
        }
    }

    fn skip_member_item(&mut self) -> Result<(), String> {
        let Some(first) = self.peek() else {
            return Ok(());
        };
        let mut line = first.line;
        while let Some(tok) = self.peek() {
            if tok.line > line {
                break;
            }
            match tok.kind {
                TokKind::Punct('}') => break,
                TokKind::Punct(',') | TokKind::Punct(';') => {
                    self.advance();
                    break;
                }
                TokKind::Punct('{') => {
                    self.skip_balanced('{', '}')?;
                    break;
                }
                TokKind::Punct('(') => {
                    self.skip_balanced('(', ')')?;
                    line = self
                        .tokens
                        .get(self.pos.saturating_sub(1))
                        .map(|t| t.line)
                        .unwrap_or(line);
                }
                _ => {
                    line = tok.line;
                    self.advance();
                }
            }
        }
        Ok(())
    }

    fn skip_member_default(&mut self) -> Result<(), String> {
        let Some(first) = self.peek() else {
            return Ok(());
        };
        let mut line = first.line;
        while let Some(tok) = self.peek() {
            if tok.line > line {
                break;
            }
            match tok.kind {
                TokKind::Punct(',') | TokKind::Punct(';') | TokKind::Punct('}') => break,
                TokKind::Punct('(') => {
                    self.skip_balanced('(', ')')?;
                }
                TokKind::Punct('[') => {
                    self.skip_balanced('[', ']')?;
                }
                TokKind::Punct('{') => {
                    self.skip_balanced('{', '}')?;
                }
                _ => {
                    line = tok.line;
                    self.advance();
                }
            }
        }
        Ok(())
    }

    fn parse_fn(
        &mut self,
        attrs: ParsedAttrs,
        is_static: bool,
        owner: Option<&str>,
    ) -> Result<Option<SymbolEntry>, String> {
        let fn_tok = self.expect_ident("fn")?;
        let mut is_vm_decl = attrs.has_vm;
        if self.is_punct('.') {
            self.advance();
            let dialect = self.expect_ident("fn dialect")?;
            if dialect.text == "vm" {
                is_vm_decl = true;
            }
        }
        let first_name = self.expect_ident("function name")?.text.clone();
        let (parent, name) = if self.is_punct('.') {
            self.advance();
            let method = self.expect_ident("method name")?.text.clone();
            (Some(first_name), method)
        } else {
            (None, first_name)
        };
        let generics = self.parse_generic_names()?;
        let open_paren = self.expect_punct('(')?;
        let (params, modes) = self.parse_params(open_paren.line)?;
        let close_paren_line = self
            .tokens
            .get(self.pos.saturating_sub(1))
            .map(|t| t.line)
            .unwrap_or(open_paren.line);

        let had_arrow = if matches!(self.peek().map(|t| &t.kind), Some(TokKind::Arrow)) {
            self.advance();
            true
        } else {
            false
        };
        let returns = if self.should_parse_ret(had_arrow, close_paren_line) {
            self.parse_type_expr()?
        } else {
            "void".to_string()
        };

        let mut has_body = false;
        let span_end = if self.is_punct('{') {
            has_body = true;
            let (_, end) = self.skip_fn_body()?;
            end + 1
        } else {
            if self.is_punct(';') {
                self.advance();
            }
            self.tokens
                .get(self.pos.saturating_sub(1))
                .map(|t| t.end)
                .unwrap_or(fn_tok.end)
        };
        let span = Some((fn_tok.start, span_end.saturating_sub(fn_tok.start)));
        let qualified = match (parent.as_deref(), owner) {
            (Some(p), _) => format!("{p}.{name}"),
            (None, Some(o)) => format!("{o}.{name}"),
            (None, None) => name,
        };
        let has_owner = owner.is_some() || parent.is_some();
        Ok(Some(SymbolEntry {
            name: qualified,
            kind: if has_owner {
                SymbolKind::Method
            } else {
                SymbolKind::Fn
            },
            is_pub: attrs.is_pub,
            is_vm_decl,
            arity: params.len(),
            signature: Some(LogicalSignature {
                parameters: params,
                parameter_modes: modes,
                returns,
                is_static,
                has_self: has_owner && !is_static,
                generics,
                attributes: attrs.raw_attrs,
            }),
            has_body,
            source_span: span,
            verification: VerificationLevel::Declared,
        }))
    }

    fn should_parse_ret(&self, had_arrow: bool, close_line: usize) -> bool {
        let Some(tok) = self.peek() else {
            return false;
        };
        if matches!(
            tok.kind,
            TokKind::Punct('{') | TokKind::Punct(';') | TokKind::Punct('}') | TokKind::Punct(',')
        ) {
            return false;
        }
        if had_arrow {
            return true;
        }
        if tok.line > close_line
            && (matches!(tok.kind, TokKind::Punct('#'))
                || (tok.kind == TokKind::Ident
                    && matches!(
                        tok.text.as_str(),
                        "pub"
                            | "fn"
                            | "static"
                            | "type"
                            | "enum"
                            | "ext"
                            | "spec"
                            | "use"
                            | "alias"
                            | "c"
                    )))
        {
            return false;
        }
        true
    }

    fn parse_params(&mut self, open_line: usize) -> Result<(Vec<String>, Vec<String>), String> {
        let mut params = Vec::new();
        let mut modes = Vec::new();
        loop {
            if self.is_punct(')') {
                self.advance();
                return Ok((params, modes));
            }
            if self.peek().is_none() {
                return Err(format!("line {open_line}: unclosed parameter list `(`"));
            }
            if self.is_punct('.') && matches!(self.peek_n(1).map(|t| &t.kind), Some(TokKind::Punct('.')))
            {
                // Variadic `...`
                while !self.is_punct(')') && self.peek().is_some() {
                    self.advance();
                }
                continue;
            }
            let mut mode = "View";
            if let Some(tok) = self.peek() {
                if tok.kind == TokKind::Ident {
                    let m = match tok.text.as_str() {
                        "mut" => Some("Mut"),
                        "move" => Some("Move"),
                        "take" => Some("Take"),
                        "view" => Some("View"),
                        _ => None,
                    };
                    if let Some(mode_name) = m {
                        if let Some(next) = self.peek_n(1) {
                            if next.kind == TokKind::Ident
                                && !matches!(
                                    self.peek_n(2).map(|t| &t.kind),
                                    Some(TokKind::Punct(':'))
                                        | Some(TokKind::Punct('='))
                                        | Some(TokKind::Punct(','))
                                        | Some(TokKind::Punct(')'))
                                )
                            {
                                mode = mode_name;
                                self.advance();
                            }
                        }
                    }
                }
            }
            let pname = self.expect_ident("parameter name")?.text.clone();
            if pname == "self" {
                let typed_self = if self.is_punct(':') {
                    self.advance();
                    Some(self.parse_type_expr()?)
                } else if !self.is_punct(',') && !self.is_punct(')') {
                    Some(self.parse_type_expr()?)
                } else {
                    None
                };
                if let Some(pty) = typed_self {
                    params.push(pty);
                    modes.push(mode.to_string());
                }
                if self.is_punct(',') {
                    self.advance();
                } else if !self.is_punct(')') {
                    let (line, text) = self
                        .peek()
                        .map(|t| (t.line, t.text.as_str()))
                        .unwrap_or((open_line, "EOF"));
                    return Err(format!(
                        "line {line}: expected `,` or `)` after `self`, found `{text}`"
                    ));
                }
                continue;
            }
            if self.is_punct(':') {
                self.advance();
            }
            let pty = if !self.is_punct(',') && !self.is_punct(')') && !self.is_punct('=') {
                self.parse_type_expr()?
            } else {
                "unknown".to_string()
            };
            if self.is_punct('=') {
                self.advance();
                while let Some(tok) = self.peek() {
                    if matches!(tok.kind, TokKind::Punct(',') | TokKind::Punct(')')) {
                        break;
                    }
                    match tok.kind {
                        TokKind::Punct('(') => {
                            self.skip_balanced('(', ')')?;
                        }
                        TokKind::Punct('[') => {
                            self.skip_balanced('[', ']')?;
                        }
                        TokKind::Punct('{') => {
                            self.skip_balanced('{', '}')?;
                        }
                        _ => {
                            self.advance();
                        }
                    }
                }
            }
            params.push(pty);
            modes.push(mode.to_string());
            if self.is_punct(',') {
                self.advance();
            } else if !self.is_punct(')') {
                let (line, text) = self
                    .peek()
                    .map(|t| (t.line, t.text.as_str()))
                    .unwrap_or((open_line, "EOF"));
                return Err(format!(
                    "line {line}: expected `,` or `)` in params, found `{text}`"
                ));
            }
        }
    }

    fn parse_type_expr(&mut self) -> Result<String, String> {
        let mut prefixes = Vec::new();
        loop {
            if self.is_punct('?')
                || self.is_punct('!')
                || self.is_punct('~')
                || self.is_punct('*')
                || self.is_punct('&')
            {
                prefixes.push(self.advance().unwrap().text.clone());
                continue;
            }
            if self.is_punct('[') {
                let open_line = self.advance().unwrap().line;
                let mut inner = String::new();
                while let Some(tok) = self.peek() {
                    if tok.kind == TokKind::Punct(']') {
                        break;
                    }
                    inner.push_str(&tok.text);
                    self.advance();
                }
                if !self.is_punct(']') {
                    return Err(format!("line {open_line}: unclosed `[` in type"));
                }
                self.advance();
                prefixes.push(format!("[{inner}]"));
                continue;
            }
            break;
        }

        if self.is_punct('(') {
            let (s, e) = self.skip_balanced('(', ')')?;
            let inner = self.src[s..e].trim();
            let mut base = if inner.is_empty() {
                "unit".to_string()
            } else {
                format!("({inner})")
            };
            for p in prefixes.into_iter().rev() {
                base = apply_prefix_type(&p, base);
            }
            return Ok(base);
        }

        let ident = self.expect_ident("type name")?.text.clone();
        if ident == "fn" && self.is_punct('(') {
            let (s, e) = self.skip_balanced('(', ')')?;
            let mut sig = format!("fn({})", self.src[s..e].trim());
            if !self.is_punct('{')
                && !self.is_punct(',')
                && !self.is_punct(';')
                && !self.is_punct('=')
                && !self.is_punct(')')
                && !self.is_punct('}')
            {
                let ret = self.parse_type_expr()?;
                sig.push(' ');
                sig.push_str(&ret);
            }
            return Ok(sig);
        }

        let mut base = match ident.as_str() {
            "void" => "void".to_string(),
            "String" => "Str".to_string(),
            other => other.to_string(),
        };
        while self.is_punct('.') || matches!(self.peek().map(|t| &t.kind), Some(TokKind::DoubleColon))
        {
            let sep = self.advance().unwrap();
            let seg = self.expect_ident("qualified type segment")?;
            base.push_str(&sep.text);
            base.push_str(&seg.text);
        }
        if self.is_punct('<') {
            let open_line = self.advance().unwrap().line;
            base.push('<');
            let mut first = true;
            loop {
                if self.is_punct('>') {
                    self.advance();
                    base.push('>');
                    break;
                }
                if !first {
                    if self.is_punct(',') {
                        self.advance();
                        base.push_str(", ");
                    } else {
                        return Err(format!("line {open_line}: expected `,` or `>` in generic type"));
                    }
                }
                let arg = self.parse_type_expr()?;
                base.push_str(&arg);
                first = false;
            }
        }
        if self.is_punct('?') {
            self.advance();
            base = format!("?{base}");
        }
        for p in prefixes.into_iter().rev() {
            base = apply_prefix_type(&p, base);
        }
        Ok(base)
    }
}

fn apply_prefix_type(prefix: &str, inner: String) -> String {
    match prefix {
        "*" => format!("*{inner}"),
        "&" => format!("&{inner}"),
        "~" => format!("Future<{inner}>"),
        "[]" => format!("[]{inner}"),
        p if p.starts_with('[') && p.ends_with(']') => {
            let size = &p[1..p.len() - 1];
            format!("[{inner}]{size}")
        }
        p => format!("{p}{inner}"),
    }
}

fn split_top_commas(raw: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut depth = 0usize;
    let mut start = 0usize;
    for (idx, ch) in raw.char_indices() {
        match ch {
            '(' | '[' | '{' => depth += 1,
            ')' | ']' | '}' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => {
                parts.push(&raw[start..idx]);
                start = idx + 1;
            }
            _ => {}
        }
    }
    parts.push(&raw[start..]);
    parts
}

pub fn parse_stdlib_layer(content: &str, kind: LayerKind, file: String) -> LayerInventory {
    let content_hash = fnv1a64(content);
    let tokens = match tokenize(content) {
        Ok(t) => t,
        Err(error) => {
            return LayerInventory {
                kind,
                file,
                content_hash,
                parse: ParseStatus::Failed { error },
                symbols: Vec::new(),
            };
        }
    };
    let mut parser = SurfaceParser {
        src: content,
        tokens: &tokens,
        pos: 0,
    };
    let mut symbols = match parser.parse_layer() {
        Ok(s) => s,
        Err(error) => {
            return LayerInventory {
                kind,
                file,
                content_hash,
                parse: ParseStatus::Failed { error },
                symbols: Vec::new(),
            };
        }
    };
    let symbol_count = symbols.len();
    symbols.sort_by(|a, b| a.name.cmp(&b.name));
    LayerInventory {
        kind,
        file,
        content_hash,
        parse: ParseStatus::Parsed { symbol_count },
        symbols,
    }
}

pub fn source_has_body(content: &str, span: Option<(usize, usize)>) -> bool {
    let Some((offset, length)) = span else {
        return false;
    };
    let Some(source) = content.get(offset..offset.saturating_add(length)) else {
        return false;
    };
    let Ok(tokens) = tokenize(source) else {
        return false;
    };
    let mut parentheses = 0usize;
    for tok in &tokens {
        match tok.kind {
            TokKind::Punct('(') => parentheses += 1,
            TokKind::Punct(')') => parentheses = parentheses.saturating_sub(1),
            TokKind::Punct('{') if parentheses == 0 => return true,
            _ => {}
        }
    }
    false
}

/// Extract bare imports from `CORE_MODULES` and count arguments at `mod.sym(...)`
/// / `sym(...)` call sites in `source` so `host::verify_rust_ast_call` checks real
/// core producer calls without requiring legacy AST.
pub fn scan_rust_calls(
    source: &str,
    core_modules: &[&str],
) -> AutoResult<Vec<(String, String, usize)>> {
    let mut bare_imports: BTreeMap<String, String> = BTreeMap::new();
    for u in scan_uses(source) {
        if !u.is_wildcard && !u.is_c_import && !u.is_rust_import && !u.is_python_import {
            let core_mod = u
                .module
                .rsplit('.')
                .next()
                .filter(|m| core_modules.contains(m));
            if let Some(m) = core_mod {
                for item in u.items {
                    bare_imports.insert(item, m.to_string());
                }
            }
        }
    }
    let tokens = tokenize(source).map_err(AutoError::Msg)?;
    let mut calls = Vec::new();
    let core_set: HashSet<&str> = core_modules.iter().copied().collect();
    let mut i = 0usize;
    while i < tokens.len() {
        // Pattern 1: `mod.method(...)`
        if i + 3 < tokens.len()
            && tokens[i].kind == TokKind::Ident
            && tokens[i + 1].kind == TokKind::Punct('.')
            && tokens[i + 2].kind == TokKind::Ident
            && tokens[i + 3].kind == TokKind::Punct('(')
            && core_set.contains(tokens[i].text.as_str())
        {
            let arity = count_call_arity(&tokens, i + 3);
            calls.push((tokens[i].text.clone(), tokens[i + 2].text.clone(), arity));
            i += 4;
            continue;
        }
        // Pattern 2: `bare_sym(...)`
        if i + 1 < tokens.len()
            && tokens[i].kind == TokKind::Ident
            && tokens[i + 1].kind == TokKind::Punct('(')
            && (i == 0 || tokens[i - 1].kind != TokKind::Punct('.'))
        {
            if let Some(mod_name) = bare_imports.get(&tokens[i].text) {
                let arity = count_call_arity(&tokens, i + 1);
                calls.push((mod_name.clone(), tokens[i].text.clone(), arity));
                i += 2;
                continue;
            }
        }
        i += 1;
    }
    Ok(calls)
}

fn count_call_arity(tokens: &[Tok], open_paren_idx: usize) -> usize {
    let mut depth = 0usize;
    let mut has_tokens = false;
    let mut commas = 0usize;
    for tok in &tokens[open_paren_idx..] {
        match tok.kind {
            TokKind::Punct('(') | TokKind::Punct('[') | TokKind::Punct('{') => {
                if depth > 0 {
                    has_tokens = true;
                }
                depth += 1;
            }
            TokKind::Punct(')') | TokKind::Punct(']') | TokKind::Punct('}') => {
                depth -= 1;
                if depth == 0 {
                    return if has_tokens { commas + 1 } else { 0 };
                }
                has_tokens = true;
            }
            TokKind::Punct(',') if depth == 1 => {
                commas += 1;
            }
            _ => {
                if depth >= 1 {
                    has_tokens = true;
                }
            }
        }
    }
    0
}

pub struct CSurfaceSummary {
    pub ext_types: HashSet<String>,
    pub top_level_fns: Vec<String>,
}

/// Inspect a `.at`/`.c.at` layer for C assembly validation without legacy AST.
pub fn scan_c_surface(source: &str) -> AutoResult<CSurfaceSummary> {
    let tokens = tokenize(source).map_err(AutoError::Msg)?;
    let mut parser = SurfaceParser {
        src: source,
        tokens: &tokens,
        pos: 0,
    };
    let entries = parser.parse_layer().map_err(AutoError::Msg)?;
    let mut ext_types = HashSet::new();
    let mut top_level_fns = Vec::new();
    for entry in entries {
        match entry.kind {
            SymbolKind::Method => {
                if let Some((owner, _)) = entry.name.split_once('.') {
                    ext_types.insert(owner.to_string());
                }
            }
            SymbolKind::Fn if entry.has_body => {
                top_level_fns.push(entry.name);
            }
            SymbolKind::Fn => {
                // Non-`c`/`fn.c` top-level declarations already checked by caller.
                top_level_fns.push(entry.name);
            }
            _ => {}
        }
    }
    Ok(CSurfaceSummary {
        ext_types,
        top_level_fns,
    })
}

/// Scan `Target.method(...)` calls inside `source` targeting any type in
/// `stdlib_ext_types` (used by `emit_c_assembly`).
pub fn check_c_ext_calls(source: &str, stdlib_ext_types: &HashSet<String>) -> AutoResult<()> {
    let tokens = tokenize(source).map_err(AutoError::Msg)?;
    for i in 0..tokens.len().saturating_sub(3) {
        if tokens[i].kind == TokKind::Ident
            && tokens[i + 1].kind == TokKind::Punct('.')
            && tokens[i + 2].kind == TokKind::Ident
            && tokens[i + 3].kind == TokKind::Punct('(')
            && stdlib_ext_types.contains(tokens[i].text.as_str())
        {
            return Err(format!(
                "STDASSEMBLY.TARGET_UNSUPPORTED: {}.{}: stdlib ext face has no C emission — bind the c.* provider directly (e.g. use c.stdio)",
                tokens[i].text, tokens[i + 2].text
            )
            .into());
        }
    }
    Ok(())
}
