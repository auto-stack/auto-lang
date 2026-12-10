//! Standalone surface parser for `api.at` API contracts (PLAN-1319).
//!
//! Extracts `[pub] type`, `[pub] enum`, type aliases (`type A = Target`), and
//! `#[api(...)]` functions (plus verbatim handler `body_source`) directly from
//! `.at` source with zero dependency on legacy `auto-lang-core` or `Parser`.

use crate::contract::ResponseKind;
use crate::types::{ApiAttrs, ApiEndpoint, ApiField, ApiModule, ApiParam, ApiType};

/// API annotation parser for `#[api(...)]` attributes.
pub struct ApiAnnotationParser;

impl ApiAnnotationParser {
    /// Parse API annotation string (content inside `#[api(...)]`).
    ///
    /// Supports formats:
    /// - `#[api]` - Simple annotation
    /// - `#[api(method = "GET")]` - With method
    /// - `#[api(path = "/users/:id")]` - With path
    /// - `#[api(method = "POST", path = "/users")]` - Multiple attributes
    pub fn parse(annotation_content: &str) -> ApiAttrs {
        let mut attrs = ApiAttrs::new();

        if annotation_content.trim().is_empty() {
            return attrs;
        }

        for part in annotation_content.split(',') {
            let part = part.trim();
            if let Some((key, value)) = part.split_once('=') {
                let key = key.trim();
                let value = value.trim().trim_matches('"').trim_matches('\'');

                match key {
                    "method" => attrs.method = Some(value.to_string()),
                    "path" => attrs.path = Some(value.to_string()),
                    "name" => attrs.name = Some(value.to_string()),
                    "auth" => attrs.auth = value.eq_ignore_ascii_case("true"),
                    "cache" => {
                        if let Ok(seconds) = value.parse::<u32>() {
                            attrs.cache = Some(seconds);
                        }
                    }
                    _ => {
                        attrs.custom.insert(key.to_string(), value.to_string());
                    }
                }
            }
        }

        attrs
    }
}

/// API contract extractor.
pub struct ApiExtractor {}

impl ApiExtractor {
    pub fn new() -> Self {
        Self {}
    }

    /// Parse `source` (an `api.at` module) into an [`ApiModule`], preserving
    /// type declarations, aliases, endpoints, and verbatim endpoint `body_source`.
    pub fn extract_from_source(
        &self,
        module_name: &str,
        source: &str,
    ) -> Result<ApiModule, String> {
        let tokens = tokenize(source)?;
        let mut parser = SurfaceParser {
            src: source,
            tokens: &tokens,
            pos: 0,
        };
        parser.parse_module(module_name)
    }
}

impl Default for ApiExtractor {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum TokKind {
    Ident,
    Str,
    Arrow,      // ->
    DoubleColon,// ::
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
        if b == b' ' || b == b'\t' || b == b'\r' {
            i += 1;
            continue;
        }
        if b == b'\n' {
            line += 1;
            i += 1;
            continue;
        }
        // Line comment `//`
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
            i += 2;
            while i < len && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        // Block comment `/* ... */`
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
        // Quoted string literals `"..."`
        if b == b'"' {
            let start = i;
            let start_line = line;
            i += 1;
            let mut closed = false;
            while i < len {
                let c = bytes[i];
                if c == b'\\' {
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
                    line += 1;
                }
                if c == b'"' {
                    i += 1;
                    closed = true;
                    break;
                }
                i += 1;
            }
            if !closed {
                return Err(format!("line {start_line}: unclosed string literal"));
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
        // Single-quoted literal `'...'`
        if b == b'\'' {
            let start = i;
            let start_line = line;
            i += 1;
            let mut closed = false;
            while i < len {
                let c = bytes[i];
                if c == b'\\' {
                    if i + 1 < len {
                        i += 2;
                        continue;
                    }
                    break;
                }
                if c == b'\n' {
                    break;
                }
                if c == b'\'' {
                    i += 1;
                    closed = true;
                    break;
                }
                i += 1;
            }
            if !closed {
                return Err(format!("line {start_line}: unclosed char/string literal"));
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
        // Multi-char operators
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
        // Identifiers / keywords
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
        // Numbers
        if b.is_ascii_digit() {
            let start = i;
            i += 1;
            while i < len
                && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'.')
            {
                // Keep `.` inside float only if followed by a digit.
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
        // Single-byte UTF-8 / ASCII punctuators & chars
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

    fn parse_module(&mut self, module_name: &str) -> Result<ApiModule, String> {
        let mut types = Vec::new();
        let mut endpoints = Vec::new();
        let mut pending_api: Option<ApiAttrs> = None;

        while let Some(tok) = self.peek() {
            if self.is_punct(';') {
                self.advance();
                continue;
            }
            if self.is_punct('#') {
                if let Some(attr) = self.parse_attribute()? {
                    pending_api = Some(attr);
                }
                continue;
            }
            if self.is_punct('}') || self.is_punct(')') || self.is_punct(']') {
                return Err(format!(
                    "line {}: unexpected closing delimiter `{}`",
                    tok.line, tok.text
                ));
            }

            let is_pub = if self.is_ident("pub") {
                self.advance();
                true
            } else {
                false
            };

            if self.is_ident("type") {
                pending_api = None;
                types.push(self.parse_type_decl()?);
                continue;
            }
            if self.is_ident("enum") {
                pending_api = None;
                types.push(self.parse_enum_decl()?);
                continue;
            }
            if self.is_ident("use") {
                pending_api = None;
                self.skip_use_stmt()?;
                continue;
            }
            if self.is_ident("async") {
                self.advance();
                if self.is_ident("fn") {
                    if let Some(ep) = self.parse_fn_decl(pending_api.take())? {
                        endpoints.push(ep);
                    }
                    continue;
                }
                let _ = is_pub;
                self.skip_top_statement()?;
                continue;
            }
            if self.is_ident("fn") {
                if let Some(ep) = self.parse_fn_decl(pending_api.take())? {
                    endpoints.push(ep);
                }
                continue;
            }

            let _ = is_pub;
            pending_api = None;
            self.skip_top_statement()?;
        }

        let mut api_module = ApiModule::new(module_name.to_string());
        api_module.types = types;
        for mut ep in endpoints {
            ep.response =
                ResponseKind::from_return_identity(&ep.return_type, &api_module.types);
            api_module.add_endpoint(ep);
        }
        Ok(api_module)
    }

    fn parse_attribute(&mut self) -> Result<Option<ApiAttrs>, String> {
        let hash = self.expect_punct('#')?;
        let line = hash.line;
        if !self.is_punct('[') {
            return Err(format!("line {line}: expected `[` after `#`"));
        }
        self.advance();
        let inner_start = self
            .peek()
            .map(|t| t.start)
            .ok_or_else(|| format!("line {line}: unclosed attribute `#[`"))?;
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
            return Err(format!("line {line}: unclosed attribute `#[`"));
        }
        let raw = self.src[inner_start..inner_end].trim();
        if raw == "api" {
            return Ok(Some(ApiAnnotationParser::parse("")));
        }
        if let Some(rest) = raw.strip_prefix("api") {
            let trimmed = rest.trim();
            if trimmed.is_empty() {
                return Ok(Some(ApiAnnotationParser::parse("")));
            }
            if trimmed.starts_with('(') && trimmed.ends_with(')') {
                let inner = &trimmed[1..trimmed.len() - 1];
                return Ok(Some(ApiAnnotationParser::parse(inner)));
            }
        }
        Ok(None)
    }

    fn skip_use_stmt(&mut self) -> Result<(), String> {
        let use_tok = self.expect_ident("use")?;
        let mut line = use_tok.line;
        if self.is_punct('.') {
            self.advance();
            if self.peek().is_some() {
                line = self.advance().unwrap().line;
            }
        }
        while let Some(tok) = self.peek() {
            if tok.line > line {
                break;
            }
            if matches!(tok.kind, TokKind::Punct(';')) {
                self.advance();
                break;
            }
            if matches!(tok.kind, TokKind::Punct('{')) {
                self.skip_balanced('{', '}')?;
                break;
            }
            line = tok.line;
            self.advance();
        }
        Ok(())
    }

    fn skip_top_statement(&mut self) -> Result<(), String> {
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

    fn skip_angle_generics(&mut self) -> Result<(), String> {
        if !self.is_punct('<') {
            return Ok(());
        }
        let line = self.advance().unwrap().line;
        let mut depth = 1usize;
        while let Some(tok) = self.advance() {
            if tok.kind == TokKind::Punct('<') {
                depth += 1;
            } else if tok.kind == TokKind::Punct('>') {
                depth -= 1;
                if depth == 0 {
                    return Ok(());
                }
            }
        }
        Err(format!("line {line}: unclosed `<` in generic parameters"))
    }

    fn parse_enum_decl(&mut self) -> Result<ApiType, String> {
        self.expect_ident("enum")?;
        let name = self.expect_ident("enum name")?.text.clone();
        self.skip_angle_generics()?;
        if self.is_punct('{') {
            self.skip_balanced('{', '}')?;
        }
        Ok(ApiType {
            name,
            fields: Vec::new(),
            doc: None,
            alias_of: None,
        })
    }

    fn parse_type_decl(&mut self) -> Result<ApiType, String> {
        self.expect_ident("type")?;
        let name = self.expect_ident("type name")?.text.clone();
        self.skip_angle_generics()?;

        if self.is_punct('=') {
            self.advance();
            if self.is_punct('{') {
                let fields = self.parse_record_fields()?;
                return Ok(ApiType {
                    name,
                    fields,
                    doc: None,
                    alias_of: None,
                });
            }
            let target = self.parse_type_expr()?;
            if self.is_punct(';') {
                self.advance();
            }
            return Ok(ApiType {
                name,
                fields: Vec::new(),
                doc: None,
                alias_of: Some(target),
            });
        }

        if self.is_punct('{') {
            let fields = self.parse_record_fields()?;
            return Ok(ApiType {
                name,
                fields,
                doc: None,
                alias_of: None,
            });
        }

        let Some(tok) = self.peek() else {
            return Err(format!("expected `{{` or `=` after `type {name}`, found EOF"));
        };
        Err(format!(
            "line {}: expected `{{` or `=` after `type {name}`, found `{}`",
            tok.line, tok.text
        ))
    }

    fn parse_record_fields(&mut self) -> Result<Vec<ApiField>, String> {
        let open_tok = self.expect_punct('{')?;
        let line = open_tok.line;
        let mut fields = Vec::new();

        loop {
            while self.is_punct(',') || self.is_punct(';') {
                self.advance();
            }
            if self.is_punct('}') {
                self.advance();
                return Ok(fields);
            }
            let Some(tok) = self.peek() else {
                return Err(format!("line {line}: unclosed type body `{{`"));
            };

            // Skip methods inside type block: `[pub] [static] [mut] fn ...`
            if self.looks_like_type_method() {
                self.skip_type_method()?;
                continue;
            }

            if tok.kind != TokKind::Ident {
                return Err(format!(
                    "line {}: expected field name or `}}`, found `{}`",
                    tok.line, tok.text
                ));
            }
            let field_name = self.advance().unwrap().text.clone();
            if self.is_punct(':') {
                self.advance();
            }
            let ty = self.parse_type_expr()?;
            let default = if self.is_punct('=') {
                self.advance();
                self.skip_default_value(&[',', ';', '}'])?;
                Some("...".to_string())
            } else {
                None
            };
            fields.push(ApiField {
                name: field_name,
                optional: ty.starts_with('?'),
                ty,
                default,
            });
        }
    }

    fn looks_like_type_method(&self) -> bool {
        let mut idx = 0usize;
        if matches!(self.peek_n(idx).map(|t| t.text.as_str()), Some("pub")) {
            idx += 1;
        }
        if matches!(self.peek_n(idx).map(|t| t.text.as_str()), Some("static")) {
            idx += 1;
        }
        if matches!(self.peek_n(idx).map(|t| t.text.as_str()), Some("mut")) {
            idx += 1;
        }
        if matches!(self.peek_n(idx).map(|t| t.text.as_str()), Some("async")) {
            idx += 1;
        }
        matches!(self.peek_n(idx).map(|t| (&t.kind, t.text.as_str())), Some((TokKind::Ident, "fn")))
    }

    fn skip_type_method(&mut self) -> Result<(), String> {
        while let Some(tok) = self.peek() {
            if matches!(tok.kind, TokKind::Punct(';')) {
                self.advance();
                break;
            }
            if matches!(tok.kind, TokKind::Punct('}')) {
                break;
            }
            if matches!(tok.kind, TokKind::Punct('{')) {
                self.skip_balanced('{', '}')?;
                break;
            }
            if matches!(tok.kind, TokKind::Punct('(')) {
                self.skip_balanced('(', ')')?;
                continue;
            }
            self.advance();
        }
        Ok(())
    }

    fn skip_default_value(&mut self, stops: &[char]) -> Result<(), String> {
        let Some(first) = self.peek() else {
            return Ok(());
        };
        let mut anchor_line = first.line;
        while let Some(tok) = self.peek() {
            if tok.line > anchor_line {
                break;
            }
            if let TokKind::Punct(ch) = tok.kind {
                if stops.contains(&ch) {
                    break;
                }
                match ch {
                    '(' => {
                        self.skip_balanced('(', ')')?;
                        anchor_line = self
                            .tokens
                            .get(self.pos.saturating_sub(1))
                            .map(|t| t.line)
                            .unwrap_or(anchor_line);
                        continue;
                    }
                    '[' => {
                        self.skip_balanced('[', ']')?;
                        anchor_line = self
                            .tokens
                            .get(self.pos.saturating_sub(1))
                            .map(|t| t.line)
                            .unwrap_or(anchor_line);
                        continue;
                    }
                    '{' => {
                        self.skip_balanced('{', '}')?;
                        anchor_line = self
                            .tokens
                            .get(self.pos.saturating_sub(1))
                            .map(|t| t.line)
                            .unwrap_or(anchor_line);
                        continue;
                    }
                    _ => {}
                }
            }
            anchor_line = tok.line;
            self.advance();
        }
        Ok(())
    }

    fn parse_fn_decl(&mut self, api_attrs: Option<ApiAttrs>) -> Result<Option<ApiEndpoint>, String> {
        self.expect_ident("fn")?;
        if self.is_punct('.') {
            // Skip `fn.vm` / `fn.c` variant suffix.
            self.advance();
            let _ = self.expect_ident("fn dialect")?;
        }
        let mut fn_name = self.expect_ident("function name")?.text.clone();
        while self.is_punct('.') {
            self.advance();
            let method = self.expect_ident("method name")?;
            fn_name = method.text.clone();
        }
        self.skip_angle_generics()?;

        let open_paren = self.expect_punct('(')?;
        let params = self.parse_fn_params(open_paren.line)?;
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

        let return_type = if self.should_parse_return_type(had_arrow, close_paren_line) {
            let raw = self.parse_type_expr()?;
            if let Some(inner) = raw.strip_prefix('~') {
                format!("Future<{inner}>")
            } else {
                raw
            }
        } else {
            "void".to_string()
        };

        let body_source = if self.is_punct('{') {
            let (body_start, body_end) = self.skip_balanced('{', '}')?;
            Some(self.src[body_start..body_end].to_string())
        } else {
            if self.is_punct(';') {
                self.advance();
            }
            None
        };

        let Some(attrs) = api_attrs else {
            return Ok(None);
        };

        let mut ep = ApiEndpoint::new(fn_name, attrs);
        ep.params = params;
        ep.return_type = return_type;
        ep.body_source = body_source;
        Ok(Some(ep))
    }

    fn should_parse_return_type(&self, had_arrow: bool, close_paren_line: usize) -> bool {
        let Some(tok) = self.peek() else {
            return false;
        };
        if matches!(tok.kind, TokKind::Punct('{') | TokKind::Punct(';')) {
            return false;
        }
        if had_arrow {
            return true;
        }
        if tok.line > close_paren_line
            && (matches!(tok.kind, TokKind::Punct('#'))
                || (tok.kind == TokKind::Ident
                    && matches!(
                        tok.text.as_str(),
                        "pub" | "fn" | "type" | "enum" | "use" | "let" | "var" | "const" | "async"
                    )))
        {
            return false;
        }
        true
    }

    fn parse_fn_params(&mut self, open_line: usize) -> Result<Vec<ApiParam>, String> {
        let mut params = Vec::new();
        loop {
            if self.is_punct(')') {
                self.advance();
                return Ok(params);
            }
            let Some(tok) = self.peek() else {
                return Err(format!("line {open_line}: unclosed parameter list `(`"));
            };

            // Skip optional parameter mode keyword (`mut x str`, etc.)
            if tok.kind == TokKind::Ident
                && matches!(tok.text.as_str(), "mut" | "take" | "move" | "view")
            {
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
                        self.advance();
                    }
                }
            }

            let name = self.expect_ident("parameter name")?.text.clone();
            if name == "self" {
                if self.is_punct(':') {
                    self.advance();
                    let _ = self.parse_type_expr()?;
                }
                if self.is_punct(',') {
                    self.advance();
                } else if !self.is_punct(')') {
                    let next = self.peek().map(|t| t.text.as_str()).unwrap_or("EOF");
                    return Err(format!(
                        "line {open_line}: expected `,` or `)` after parameter `self`, found `{next}`"
                    ));
                }
                continue;
            }

            if self.is_punct(':') {
                self.advance();
            }
            let ty = self.parse_type_expr()?;
            let default = if self.is_punct('=') {
                self.advance();
                self.skip_default_value(&[',', ')'])?;
                Some("...".to_string())
            } else {
                None
            };
            params.push(ApiParam {
                name,
                optional: ty.starts_with("May<"),
                ty,
                default,
            });

            if self.is_punct(',') {
                self.advance();
            } else if !self.is_punct(')') {
                let (line, text) = self
                    .peek()
                    .map(|t| (t.line, t.text.as_str()))
                    .unwrap_or((open_line, "EOF"));
                return Err(format!(
                    "line {line}: expected `,` or `)` in parameter list, found `{text}`"
                ));
            }
        }
    }

    fn parse_type_expr(&mut self) -> Result<String, String> {
        let mut out = String::new();

        // Prefix modifiers: `?`, `!`, `~`, `*`, `&`, `[]`, `[N]`
        loop {
            if self.is_punct('?')
                || self.is_punct('!')
                || self.is_punct('~')
                || self.is_punct('*')
                || self.is_punct('&')
            {
                let ch = self.advance().unwrap().text.as_str();
                out.push_str(ch);
                continue;
            }
            if self.is_punct('[') {
                let open = self.advance().unwrap();
                let open_line = open.line;
                out.push('[');
                while let Some(tok) = self.peek() {
                    if tok.kind == TokKind::Punct(']') {
                        break;
                    }
                    out.push_str(&tok.text);
                    self.advance();
                }
                if !self.is_punct(']') {
                    return Err(format!("line {open_line}: unclosed `[` in type"));
                }
                self.advance();
                out.push(']');
                continue;
            }
            break;
        }

        // Function or tuple type `(...)` / `fn(...) Ret`
        if self.is_punct('(') {
            let (s, e) = self.skip_balanced('(', ')')?;
            out.push('(');
            out.push_str(self.src[s..e].trim());
            out.push(')');
            return Ok(out);
        }

        let ident = self.expect_ident("type name")?;
        out.push_str(&ident.text);

        // `fn(Args) Ret`
        if ident.text == "fn" && self.is_punct('(') {
            let (s, e) = self.skip_balanced('(', ')')?;
            out.push('(');
            out.push_str(self.src[s..e].trim());
            out.push(')');
            if !self.is_punct('{')
                && !self.is_punct(',')
                && !self.is_punct(';')
                && !self.is_punct('=')
                && !self.is_punct(')')
                && !self.is_punct('}')
            {
                let ret = self.parse_type_expr()?;
                out.push(' ');
                out.push_str(&ret);
            }
            return Ok(out);
        }

        // Qualified path segments (`http.FileResponse` or `std::vec::Vec`)
        while self.is_punct('.') || matches!(self.peek().map(|t| &t.kind), Some(TokKind::DoubleColon))
        {
            let sep = self.advance().unwrap();
            out.push_str(&sep.text);
            let seg = self.expect_ident("qualified type segment")?;
            out.push_str(&seg.text);
        }

        // Generic arguments `<A, B>`
        if self.is_punct('<') {
            let open_line = self.advance().unwrap().line;
            out.push('<');
            let mut first = true;
            loop {
                if self.is_punct('>') {
                    self.advance();
                    out.push('>');
                    break;
                }
                if !first {
                    if self.is_punct(',') {
                        self.advance();
                        out.push_str(", ");
                    } else {
                        let next = self.peek().map(|t| t.text.as_str()).unwrap_or("EOF");
                        return Err(format!(
                            "line {open_line}: expected `,` or `>` in generic type, found `{next}`"
                        ));
                    }
                }
                if self.is_punct('>') {
                    self.advance();
                    out.push('>');
                    break;
                }
                let arg = self.parse_type_expr()?;
                out.push_str(&arg);
                first = false;
            }
        }

        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_simple_annotation() {
        let attrs = ApiAnnotationParser::parse("");
        assert!(attrs.is_simple());
    }

    #[test]
    fn test_parse_method_annotation() {
        let attrs = ApiAnnotationParser::parse(r#"method = "GET""#);
        assert_eq!(attrs.method, Some("GET".to_string()));
    }

    #[test]
    fn test_parse_multiple_attributes() {
        let attrs =
            ApiAnnotationParser::parse(r#"method = "POST", path = "/users", auth = true"#);
        assert_eq!(attrs.method, Some("POST".to_string()));
        assert_eq!(attrs.path, Some("/users".to_string()));
        assert!(attrs.auth);
    }

    #[test]
    fn test_parse_cache_attribute() {
        let attrs = ApiAnnotationParser::parse(r#"cache = 60"#);
        assert_eq!(attrs.cache, Some(60));
    }

    #[test]
    fn test_parse_custom_attribute() {
        let attrs = ApiAnnotationParser::parse(r#"custom = "value""#);
        assert_eq!(attrs.custom.get("custom"), Some(&"value".to_string()));
    }

    #[test]
    fn extract_type_decl_record_eq_and_aliases() {
        let code = r#"
use works: blank_work, make_work
use db

type User {
    id int
    name str
    note ?str = "none"
}

pub type Note = { id: int, title: str, body: str, tags: []str }
pub type Empty {}
pub type Download = http.FileResponse
type D = Future<FileResponse>
enum Status { Ready, Busy }
"#;
        let module = ApiExtractor::new()
            .extract_from_source("test", code)
            .expect("must extract mixed type declarations");
        assert_eq!(module.types.len(), 6);

        let user = &module.types[0];
        assert_eq!(user.name, "User");
        assert_eq!(user.fields.len(), 3);
        assert_eq!(user.fields[2].ty, "?str");
        assert!(user.fields[2].optional);
        assert_eq!(user.fields[2].default.as_deref(), Some("..."));

        let note = &module.types[1];
        assert_eq!(note.name, "Note");
        assert_eq!(note.fields.len(), 4);
        assert_eq!(note.fields[3].name, "tags");
        assert_eq!(note.fields[3].ty, "[]str");

        assert_eq!(module.types[2].name, "Empty");
        assert!(module.types[2].fields.is_empty());

        assert_eq!(module.types[3].alias_of.as_deref(), Some("http.FileResponse"));
        assert_eq!(module.types[4].alias_of.as_deref(), Some("Future<FileResponse>"));
        assert_eq!(module.types[5].name, "Status");
    }

    #[test]
    fn extract_endpoints_captures_body_source_and_classifications() {
        let code = r#"
pub type FileResponse = { ok: bool }
pub type Note = { id: int, title: str }

#[rs]
#[api(method = "POST", path = "/api/notes")]
pub fn create_note(title str, req UploadRequest) ~Iter<Note> {
    let n = Note { id: 1, title: title }
    return n
}

#[api(method = "GET", path = "/download")]
pub fn download() http.FileResponse {
    return http.FileResponse { ok: true }
}

#[api(
    path = "/api/workspace/open",
    method = "POST",
)]
pub fn api_workspace_open(path str)
"#;
        let module = ApiExtractor::new()
            .extract_from_source("api", code)
            .expect("must extract endpoints");
        assert_eq!(module.endpoints.len(), 3);

        let ep0 = &module.endpoints[0];
        assert_eq!(ep0.fn_name, "create_note");
        assert_eq!(ep0.return_type, "Future<Iter<Note>>");
        assert_eq!(ep0.response, ResponseKind::Stream);
        assert_eq!(ep0.params.len(), 2);
        let body = ep0.body_source.as_deref().unwrap();
        assert!(body.contains("let n = Note"), "body={body:?}");

        let ep1 = &module.endpoints[1];
        assert_eq!(ep1.return_type, "http.FileResponse");
        assert_eq!(ep1.response, ResponseKind::File);

        let ep2 = &module.endpoints[2];
        assert_eq!(ep2.fn_name, "api_workspace_open");
        assert_eq!(ep2.return_type, "void");
        assert_eq!(ep2.response, ResponseKind::Void);
        assert!(ep2.body_source.is_none());
    }

    #[test]
    fn rejects_broken_api_syntax_loudly() {
        let broken = "#[api(method=\"GET\", path=\"/value\")]\npub fn value( int { return 1 }\n";
        assert!(ApiExtractor::new()
            .extract_from_source("api", broken)
            .is_err());

        let unclosed = "pub type Work = { id: int\n";
        assert!(ApiExtractor::new()
            .extract_from_source("api", unclosed)
            .is_err());
    }
}
