//! Standalone AST-compatible surface evaluator for Auto configuration documents
//! (`pac.at` / config snippets) when the host ACE executor bridge is not
//! installed or non-scalar `args` are passed (PLAN-1319).
//!
//! Mirrors legacy `config_ast` semantics without depending on `auto-lang-core`.

use std::collections::{HashMap, HashSet};

use auto_host_runtime::{AutoError, AutoResult};
use auto_val::{Array, Node as ValNode, Obj, Value};

#[derive(Debug, Clone, PartialEq, Eq)]
enum TokKind {
    Ident,
    IntLit,
    FloatLit,
    StrLit,
    CharLit,
    Newline,
    EqEq,
    Neq,
    Le,
    Ge,
    AndAnd,
    OrOr,
    Punct(char),
}

#[derive(Debug, Clone)]
struct Tok {
    kind: TokKind,
    text: String,
    line: usize,
    start: usize,
    end: usize,
}

fn err(msg: impl Into<String>) -> AutoError {
    AutoError::Msg(msg.into())
}

fn tokenize(src: &str) -> AutoResult<Vec<Tok>> {
    let chars: Vec<char> = src.chars().collect();
    let len = chars.len();
    let mut i = 0usize;
    let mut line = 1usize;
    let mut out = Vec::new();

    while i < len {
        let ch = chars[i];
        if ch == ' ' || ch == '\t' || ch == '\r' {
            i += 1;
            continue;
        }
        if ch == '\n' {
            out.push(Tok {
                kind: TokKind::Newline,
                text: "\n".into(),
                line,
                start: i,
                end: i + 1,
            });
            line += 1;
            i += 1;
            continue;
        }
        if ch == '#' {
            i += 1;
            while i < len && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if ch == '/' && i + 1 < len && chars[i + 1] == '/' {
            i += 2;
            while i < len && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if ch == '/' && i + 1 < len && chars[i + 1] == '*' {
            i += 2;
            let mut depth = 1usize;
            while i < len && depth > 0 {
                if chars[i] == '\n' {
                    line += 1;
                }
                if chars[i] == '/' && i + 1 < len && chars[i + 1] == '*' {
                    depth += 1;
                    i += 2;
                } else if chars[i] == '*' && i + 1 < len && chars[i + 1] == '/' {
                    depth -= 1;
                    i += 2;
                } else {
                    i += 1;
                }
            }
            if depth > 0 {
                return Err(err(format!("line {line}: unclosed block comment")));
            }
            continue;
        }
        if ch == '"' {
            let start = i;
            let start_line = line;
            i += 1;
            let mut decoded = String::new();
            let mut closed = false;
            while i < len {
                let c = chars[i];
                if c == '"' {
                    i += 1;
                    closed = true;
                    break;
                }
                if c == '\\' {
                    i += 1;
                    if i >= len {
                        return Err(err(format!("line {start_line}: unclosed string literal")));
                    }
                    match chars[i] {
                        'n' => decoded.push('\n'),
                        'r' => decoded.push('\r'),
                        't' => decoded.push('\t'),
                        '\\' => decoded.push('\\'),
                        '"' => decoded.push('"'),
                        '\'' => decoded.push('\''),
                        '0' => decoded.push('\0'),
                        other => {
                            // Keep unknown escape backslashes verbatim (`"E:\Video"` -> `"E:\Video"`).
                            decoded.push('\\');
                            decoded.push(other);
                        }
                    }
                    i += 1;
                } else {
                    if c == '\n' {
                        line += 1;
                    }
                    decoded.push(c);
                    i += 1;
                }
            }
            if !closed {
                return Err(err(format!("line {start_line}: unclosed string literal")));
            }
            out.push(Tok {
                kind: TokKind::StrLit,
                text: decoded,
                line: start_line,
                start,
                end: i,
            });
            continue;
        }
        if ch == '\'' {
            let start = i;
            let start_line = line;
            i += 1;
            if i >= len {
                return Err(err(format!("line {start_line}: unclosed char literal")));
            }
            let c = if chars[i] == '\\' {
                i += 1;
                if i >= len {
                    return Err(err(format!("line {start_line}: unclosed char literal")));
                }
                let e = match chars[i] {
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    '\\' => '\\',
                    '\'' => '\'',
                    '"' => '"',
                    '0' => '\0',
                    other => other,
                };
                i += 1;
                e
            } else {
                let c = chars[i];
                i += 1;
                c
            };
            if i >= len || chars[i] != '\'' {
                return Err(err(format!("line {start_line}: unclosed char literal")));
            }
            i += 1;
            out.push(Tok {
                kind: TokKind::CharLit,
                text: c.to_string(),
                line: start_line,
                start,
                end: i,
            });
            continue;
        }
        if ch.is_ascii_digit() {
            let start = i;
            let mut is_float = false;
            while i < len && (chars[i].is_ascii_digit() || chars[i] == '_') {
                i += 1;
            }
            if i < len && chars[i] == '.' && i + 1 < len && chars[i + 1].is_ascii_digit() {
                is_float = true;
                i += 1;
                while i < len && (chars[i].is_ascii_digit() || chars[i] == '_') {
                    i += 1;
                }
            }
            out.push(Tok {
                kind: if is_float {
                    TokKind::FloatLit
                } else {
                    TokKind::IntLit
                },
                text: chars[start..i].iter().collect(),
                line,
                start,
                end: i,
            });
            continue;
        }
        if ch.is_ascii_alphabetic() || ch == '_' {
            let start = i;
            i += 1;
            while i < len && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            out.push(Tok {
                kind: TokKind::Ident,
                text: chars[start..i].iter().collect(),
                line,
                start,
                end: i,
            });
            continue;
        }
        let two = chars.get(i + 1).copied().map(|n| (ch, n));
        let multi = match two {
            Some(('=', '=')) => Some((TokKind::EqEq, "==")),
            Some(('!', '=')) => Some((TokKind::Neq, "!=")),
            Some(('<', '=')) => Some((TokKind::Le, "<=")),
            Some(('>', '=')) => Some((TokKind::Ge, ">=")),
            Some(('&', '&')) => Some((TokKind::AndAnd, "&&")),
            Some(('|', '|')) => Some((TokKind::OrOr, "||")),
            _ => None,
        };
        if let Some((kind, text)) = multi {
            out.push(Tok {
                kind,
                text: text.into(),
                line,
                start: i,
                end: i + 2,
            });
            i += 2;
            continue;
        }
        out.push(Tok {
            kind: TokKind::Punct(ch),
            text: ch.to_string(),
            line,
            start: i,
            end: i + 1,
        });
        i += 1;
    }
    Ok(out)
}

#[derive(Clone)]
enum Item {
    Pair(String, Value),
    Binding(String, Value),
    Kid(ValNode),
    AnonBlock(Vec<Item>),
    Val(Value),
}

struct SurfaceParser {
    tokens: Vec<Tok>,
    pos: usize,
}

impl SurfaceParser {
    fn new(src: &str) -> AutoResult<Self> {
        Ok(Self {
            tokens: tokenize(src)?,
            pos: 0,
        })
    }

    fn peek(&self) -> Option<&Tok> {
        self.tokens.get(self.pos)
    }

    fn peek_n(&self, n: usize) -> Option<&Tok> {
        self.tokens.get(self.pos + n)
    }

    fn advance(&mut self) -> Option<Tok> {
        let t = self.tokens.get(self.pos).cloned();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }

    fn skip_ws(&mut self) {
        while matches!(
            self.peek().map(|t| &t.kind),
            Some(TokKind::Newline | TokKind::Punct(';'))
        ) {
            self.advance();
        }
    }

    fn skip_newlines(&mut self) {
        while matches!(self.peek().map(|t| &t.kind), Some(TokKind::Newline)) {
            self.advance();
        }
    }

    fn is_punct(&self, ch: char) -> bool {
        matches!(self.peek(), Some(t) if t.kind == TokKind::Punct(ch))
    }

    fn is_kw(&self, kw: &str) -> bool {
        matches!(self.peek(), Some(t) if t.kind == TokKind::Ident && t.text == kw)
    }

    fn expect_punct(&mut self, ch: char) -> AutoResult<Tok> {
        match self.advance() {
            Some(t) if t.kind == TokKind::Punct(ch) => Ok(t),
            Some(t) => Err(err(format!(
                "line {}: expected `{ch}`, found `{}`",
                t.line, t.text
            ))),
            None => Err(err(format!("expected `{ch}`, found EOF"))),
        }
    }

    /// Look ahead for `<ident> ('-' <ident>)* ':'` on the same line.
    fn scan_pair_key_len(&self) -> Option<(usize, String)> {
        let first = self.peek()?;
        let mut name = match &first.kind {
            TokKind::Ident => first.text.clone(),
            TokKind::StrLit => {
                if matches!(self.peek_n(1).map(|t| &t.kind), Some(TokKind::Punct(':'))) {
                    return Some((2, first.text.clone()));
                }
                return None;
            }
            _ => return None,
        };
        let mut idx = 1usize;
        let mut prev_end = first.end;
        loop {
            let Some(next) = self.peek_n(idx) else {
                return None;
            };
            if next.kind == TokKind::Punct(':') {
                return Some((idx + 1, name));
            }
            if next.kind == TokKind::Punct('-') && next.start == prev_end {
                let Some(seg) = self.peek_n(idx + 1) else {
                    return None;
                };
                if seg.kind == TokKind::Ident && seg.start == next.end {
                    name.push('-');
                    name.push_str(&seg.text);
                    prev_end = seg.end;
                    idx += 2;
                    continue;
                }
            }
            return None;
        }
    }

    fn is_node_start(&self) -> bool {
        let Some(first) = self.peek() else {
            return false;
        };
        if first.kind != TokKind::Ident {
            return false;
        }
        if matches!(
            first.text.as_str(),
            "if" | "else" | "var" | "let" | "const" | "use" | "true" | "false" | "null" | "nil"
        ) {
            return false;
        }
        if matches!(
            self.peek_n(1).map(|t| &t.kind),
            Some(TokKind::Punct('(') | TokKind::Punct('{'))
        ) {
            return true;
        }
        matches!(
            self.peek_n(1).map(|t| &t.kind),
            Some(TokKind::Ident | TokKind::StrLit)
        ) && matches!(self.peek_n(2).map(|t| &t.kind), Some(TokKind::Punct('{')))
    }

    fn looks_like_object_stmt(&self) -> bool {
        let mut idx = 1usize;
        while matches!(self.peek_n(idx).map(|t| &t.kind), Some(TokKind::Newline)) {
            idx += 1;
        }
        match self.peek_n(idx).map(|t| &t.kind) {
            Some(TokKind::Punct('}')) => return true,
            Some(TokKind::StrLit)
                if matches!(self.peek_n(idx + 1).map(|t| &t.kind), Some(TokKind::Punct(':'))) =>
            {
                return true;
            }
            _ => {}
        }
        let mut depth = 1usize;
        let mut j = idx;
        while let Some(tok) = self.peek_n(j) {
            match &tok.kind {
                TokKind::Punct('{') | TokKind::Punct('(') | TokKind::Punct('[') => depth += 1,
                TokKind::Punct('}') | TokKind::Punct(')') | TokKind::Punct(']') => {
                    depth = depth.saturating_sub(1);
                    if depth == 0 {
                        return false;
                    }
                }
                TokKind::Punct(',') if depth == 1 => return true,
                TokKind::Punct(';') if depth == 1 => return false,
                TokKind::Ident
                    if depth == 1 && matches!(tok.text.as_str(), "var" | "let" | "const" | "if" | "use") =>
                {
                    return false;
                }
                _ => {}
            }
            j += 1;
        }
        false
    }

    fn parse_top_items(
        &mut self,
        env: &mut HashMap<String, Value>,
        injected: &HashSet<String>,
    ) -> AutoResult<Vec<Item>> {
        let mut items = Vec::new();
        self.skip_ws();
        while let Some(tok) = self.peek() {
            if tok.kind == TokKind::Punct('}') {
                break;
            }
            if let Some(item) = self.parse_stmt_item(env, injected)? {
                items.push(item);
            }
            self.skip_ws();
        }
        Ok(items)
    }

    fn parse_stmt_item(
        &mut self,
        env: &mut HashMap<String, Value>,
        injected: &HashSet<String>,
    ) -> AutoResult<Option<Item>> {
        if self.is_kw("use") {
            while let Some(t) = self.peek() {
                if matches!(t.kind, TokKind::Newline | TokKind::Punct(';')) {
                    break;
                }
                self.advance();
            }
            return Ok(None);
        }
        if self.is_kw("var") || self.is_kw("let") || self.is_kw("const") {
            self.advance();
            let name = match self.advance() {
                Some(t) if t.kind == TokKind::Ident => t.text,
                other => return Err(err(format!("expected binding name, found {other:?}"))),
            };
            if self.is_punct(':') {
                self.advance();
                while let Some(t) = self.peek() {
                    if t.kind == TokKind::Punct('=') {
                        break;
                    }
                    self.advance();
                }
            }
            self.expect_punct('=')?;
            let val = self.parse_expr(env, injected)?;
            if !injected.contains(&name) {
                env.insert(name.clone(), val.clone());
            }
            return Ok(Some(Item::Binding(name, val)));
        }
        if self.is_kw("if") {
            return self.parse_if_items(env, injected);
        }
        if self.is_punct('{') {
            if self.looks_like_object_stmt() {
                let obj = self.parse_object(env, injected)?;
                return Ok(Some(Item::Val(obj)));
            }
            self.advance();
            let inner = self.parse_top_items(env, injected)?;
            self.expect_punct('}')?;
            return Ok(Some(Item::AnonBlock(inner)));
        }
        if let Some((consumed, key)) = self.scan_pair_key_len() {
            self.pos += consumed;
            let val = self.parse_expr(env, injected)?;
            if !injected.contains(&key) {
                env.insert(key.clone(), val.clone());
            }
            return Ok(Some(Item::Pair(key, val)));
        }
        if self.is_node_start() {
            let node = self.parse_node(env, injected)?;
            return Ok(Some(Item::Kid(node)));
        }
        let val = self.parse_expr(env, injected)?;
        Ok(Some(Item::Val(val)))
    }

    fn skip_block_tokens(&mut self) -> AutoResult<()> {
        self.expect_punct('{')?;
        let mut depth = 1usize;
        while let Some(tok) = self.advance() {
            match tok.kind {
                TokKind::Punct('{') => depth += 1,
                TokKind::Punct('}') => {
                    depth -= 1;
                    if depth == 0 {
                        return Ok(());
                    }
                }
                _ => {}
            }
        }
        Err(err("unclosed `{`"))
    }

    fn parse_if_items(
        &mut self,
        env: &mut HashMap<String, Value>,
        injected: &HashSet<String>,
    ) -> AutoResult<Option<Item>> {
        self.advance(); // `if`
        let mut matched_body = None;
        let cond = self.parse_expr(env, injected)?;
        self.skip_newlines();
        if cond.to_bool() {
            self.expect_punct('{')?;
            let items = self.parse_top_items(env, injected)?;
            self.expect_punct('}')?;
            matched_body = Some(items);
        } else {
            self.skip_block_tokens()?;
        }
        loop {
            self.skip_newlines();
            if !self.is_kw("else") {
                break;
            }
            self.advance();
            self.skip_newlines();
            if self.is_kw("if") {
                self.advance();
                let cond = self.parse_expr(env, injected)?;
                self.skip_newlines();
                if matched_body.is_none() && cond.to_bool() {
                    self.expect_punct('{')?;
                    let items = self.parse_top_items(env, injected)?;
                    self.expect_punct('}')?;
                    matched_body = Some(items);
                } else {
                    self.skip_block_tokens()?;
                }
            } else {
                if matched_body.is_none() {
                    self.expect_punct('{')?;
                    let items = self.parse_top_items(env, injected)?;
                    self.expect_punct('}')?;
                    matched_body = Some(items);
                } else {
                    self.skip_block_tokens()?;
                }
                break;
            }
        }
        Ok(matched_body.map(Item::AnonBlock))
    }

    fn parse_node(
        &mut self,
        env: &mut HashMap<String, Value>,
        injected: &HashSet<String>,
    ) -> AutoResult<ValNode> {
        let name = self.advance().unwrap().text;
        let mut out = ValNode::new(name.as_str());
        if matches!(
            self.peek().map(|t| &t.kind),
            Some(TokKind::Ident | TokKind::StrLit)
        ) && matches!(self.peek_n(1).map(|t| &t.kind), Some(TokKind::Punct('{')))
        {
            let label = self.advance().unwrap().text;
            out.id = label.as_str().into();
            out.set_prop("_arg0", Value::str(label.as_str()));
        } else if self.is_punct('(') {
            self.advance();
            let mut next_arg = 0usize;
            while !self.is_punct(')') {
                self.skip_newlines();
                if self.is_punct(')') {
                    break;
                }
                if let Some((consumed, key)) = self.scan_pair_key_len() {
                    self.pos += consumed;
                    let val = self.parse_expr(env, injected)?;
                    out.set_prop(key.as_str(), val);
                } else {
                    let val = self.parse_expr(env, injected)?;
                    if next_arg == 0 {
                        if let Value::Str(ref s) = val {
                            if out.id.is_empty() {
                                out.id = s.clone();
                            }
                        }
                    }
                    out.set_prop(format!("_arg{next_arg}").as_str(), val);
                    next_arg += 1;
                }
                if self.is_punct(',') {
                    self.advance();
                } else {
                    self.skip_newlines();
                    if !self.is_punct(')') {
                        return Err(err("expected `,` or `)` in node args"));
                    }
                }
            }
            self.expect_punct(')')?;
        }
        self.skip_newlines();
        if self.is_punct('{') {
            self.advance();
            let items = self.parse_top_items(env, injected)?;
            self.expect_punct('}')?;
            apply_items(&items, &mut out, env, injected);
        }
        Ok(out)
    }

    fn interpolate(&self, raw: &str, env: &HashMap<String, Value>) -> String {
        if !raw.contains('$') {
            return raw.to_string();
        }
        let mut out = String::with_capacity(raw.len());
        let chars: Vec<char> = raw.chars().collect();
        let mut i = 0;
        while i < chars.len() {
            if chars[i] == '$' && i + 1 < chars.len() && chars[i + 1] == '{' {
                if let Some(rel_end) = chars[i + 2..].iter().position(|&c| c == '}') {
                    let expr_name: String = chars[i + 2..i + 2 + rel_end].iter().collect();
                    let trim = expr_name.trim();
                    let val = env
                        .get(trim)
                        .map(|v| v.to_astr().to_string())
                        .unwrap_or_else(|| trim.to_string());
                    out.push_str(&val);
                    i = i + 2 + rel_end + 1;
                    continue;
                }
            } else if chars[i] == '$' && i + 1 < chars.len() && (chars[i + 1].is_ascii_alphabetic() || chars[i + 1] == '_') {
                let start = i + 1;
                let mut end = start;
                while end < chars.len() && (chars[end].is_ascii_alphanumeric() || chars[end] == '_') {
                    end += 1;
                }
                let name: String = chars[start..end].iter().collect();
                let val = env
                    .get(&name)
                    .map(|v| v.to_astr().to_string())
                    .unwrap_or(name);
                out.push_str(&val);
                i = end;
                continue;
            }
            out.push(chars[i]);
            i += 1;
        }
        out
    }

    fn parse_array(
        &mut self,
        env: &mut HashMap<String, Value>,
        injected: &HashSet<String>,
    ) -> AutoResult<Value> {
        self.expect_punct('[')?;
        let mut arr = Array::new();
        self.skip_newlines();
        if self.is_punct(',') {
            return Err(err("unexpected leading `,` in array"));
        }
        while !self.is_punct(']') {
            if self.peek().is_none() {
                return Err(err("unclosed `[`"));
            }
            arr.push(self.parse_expr(env, injected)?);
            if self.is_punct(']') {
                break;
            }
            // Array separator grammar: require at least one `,` or newline after an element;
            // comma runs (`,,`) and comment-then-newline-then-comma are allowed.
            let mut saw_sep = false;
            while matches!(
                self.peek().map(|t| &t.kind),
                Some(TokKind::Punct(',') | TokKind::Newline)
            ) {
                saw_sep = true;
                self.advance();
            }
            if !saw_sep {
                return Err(err("expected `,` or newline between array elements"));
            }
        }
        self.expect_punct(']')?;
        Ok(Value::Array(arr))
    }

    fn parse_object(
        &mut self,
        env: &mut HashMap<String, Value>,
        injected: &HashSet<String>,
    ) -> AutoResult<Value> {
        self.expect_punct('{')?;
        let mut obj = Obj::new();
        self.skip_newlines();
        while !self.is_punct('}') {
            let Some((consumed, key)) = self.scan_pair_key_len() else {
                let found = self.peek().map(|t| t.text.as_str()).unwrap_or("EOF");
                return Err(err(format!("expected key in object, found `{found}`")));
            };
            self.pos += consumed;
            let val = self.parse_expr(env, injected)?;
            obj.set(key, val);
            if self.is_punct('}') {
                break;
            }
            // Object separator grammar (p780 asymmetric): commas are same-line-only;
            // newlines may follow a comma, NOT precede it.
            if self.is_punct(',') {
                self.advance();
                self.skip_newlines();
            } else if matches!(self.peek().map(|t| &t.kind), Some(TokKind::Newline)) {
                self.skip_newlines();
                if self.is_punct(',') {
                    return Err(err("unexpected `,` after newline in object"));
                }
            } else if !self.is_punct('}') {
                return Err(err("expected `,` or newline in object"));
            }
        }
        self.expect_punct('}')?;
        Ok(Value::obj(obj))
    }

    fn parse_primary(
        &mut self,
        env: &mut HashMap<String, Value>,
        injected: &HashSet<String>,
    ) -> AutoResult<Value> {
        if self.is_kw("if") {
            let mut temp = ValNode::new("if");
            if let Some(item) = self.parse_if_items(env, injected)? {
                if let Item::AnonBlock(items) = item {
                    let mut last = Value::Nil;
                    for it in &items {
                        match it {
                            Item::Val(v) => last = v.clone(),
                            other => apply_items(std::slice::from_ref(other), &mut temp, env, injected),
                        }
                    }
                    return Ok(last);
                }
            }
            return Ok(Value::Nil);
        }
        if self.is_punct('[') {
            return self.parse_array(env, injected);
        }
        if self.is_punct('{') {
            return self.parse_object(env, injected);
        }
        if self.is_node_start() {
            return Ok(Value::node(self.parse_node(env, injected)?));
        }
        let tok = self
            .advance()
            .ok_or_else(|| err("unexpected EOF in config expression"))?;
        match tok.kind {
            TokKind::IntLit => {
                let clean = tok.text.replace('_', "");
                if let Ok(v) = clean.parse::<i32>() {
                    Ok(Value::Int(v))
                } else {
                    Ok(Value::I64(clean.parse::<i64>().unwrap_or(0)))
                }
            }
            TokKind::FloatLit => {
                let clean = tok.text.replace('_', "");
                Ok(Value::Float(clean.parse::<f64>().unwrap_or(0.0)))
            }
            TokKind::StrLit => Ok(Value::str(self.interpolate(&tok.text, env))),
            TokKind::CharLit => Ok(Value::Char(tok.text.chars().next().unwrap_or('\0'))),
            TokKind::Ident => match tok.text.as_str() {
                "true" => Ok(Value::Bool(true)),
                "false" => Ok(Value::Bool(false)),
                "null" | "nil" | "None" => Ok(Value::Nil),
                other => Ok(env
                    .get(other)
                    .cloned()
                    .unwrap_or_else(|| Value::str(other))),
            },
            TokKind::Punct('(') => {
                let inner = self.parse_expr(env, injected)?;
                self.expect_punct(')')?;
                Ok(inner)
            }
            TokKind::Punct('-') => {
                let v = self.parse_primary(env, injected)?;
                Ok(match v {
                    Value::Int(i) => Value::Int(-i),
                    Value::I64(i) => Value::I64(-i),
                    Value::Float(f) => Value::Float(-f),
                    Value::Double(d) => Value::Double(-d),
                    other => auto_val::sub(Value::Int(0), other),
                })
            }
            TokKind::Punct('!') => Ok(Value::Bool(!self.parse_primary(env, injected)?.to_bool())),
            other => Err(err(format!(
                "line {}: unexpected token `{}` ({other:?})",
                tok.line, tok.text
            ))),
        }
    }

    fn infix_bp(tok: &Tok) -> Option<(u8, u8)> {
        match &tok.kind {
            TokKind::OrOr => Some((1, 2)),
            TokKind::AndAnd => Some((3, 4)),
            TokKind::EqEq
            | TokKind::Neq
            | TokKind::Le
            | TokKind::Ge
            | TokKind::Punct('<')
            | TokKind::Punct('>') => Some((5, 6)),
            TokKind::Punct('+') | TokKind::Punct('-') => Some((7, 8)),
            TokKind::Punct('*') | TokKind::Punct('/') | TokKind::Punct('%') => Some((9, 10)),
            _ => None,
        }
    }

    fn parse_expr(
        &mut self,
        env: &mut HashMap<String, Value>,
        injected: &HashSet<String>,
    ) -> AutoResult<Value> {
        self.expr_pratt(0, env, injected)
    }

    fn expr_pratt(
        &mut self,
        min_bp: u8,
        env: &mut HashMap<String, Value>,
        injected: &HashSet<String>,
    ) -> AutoResult<Value> {
        let mut lhs = self.parse_primary(env, injected)?;
        loop {
            if self.is_punct('.') {
                self.advance();
                let field = match self.advance() {
                    Some(t) if t.kind == TokKind::Ident => t.text,
                    other => return Err(err(format!("expected field after `.`, found {other:?}"))),
                };
                lhs = match lhs {
                    Value::Obj(obj) => obj.get(field.as_str()).unwrap_or(Value::Nil),
                    Value::Node(node) => node.get_prop(&field),
                    Value::Array(arr) if field == "len" => Value::Int(arr.len() as i32),
                    Value::Str(s) if field == "len" => Value::Int(s.len() as i32),
                    Value::String(s) if field == "len" => Value::Int(s.len() as i32),
                    _ => Value::Nil,
                };
                continue;
            }
            let Some(tok) = self.peek().cloned() else {
                break;
            };
            let Some((l_bp, r_bp)) = Self::infix_bp(&tok) else {
                break;
            };
            if l_bp < min_bp {
                break;
            }
            self.advance();
            let rhs = self.expr_pratt(r_bp, env, injected)?;
            lhs = match tok.kind {
                TokKind::OrOr => Value::Bool(lhs.to_bool() || rhs.to_bool()),
                TokKind::AndAnd => Value::Bool(lhs.to_bool() && rhs.to_bool()),
                TokKind::EqEq => Value::Bool(lhs == rhs),
                TokKind::Neq => Value::Bool(lhs != rhs),
                TokKind::Le => Value::Bool(val_f64(&lhs) <= val_f64(&rhs)),
                TokKind::Ge => Value::Bool(val_f64(&lhs) >= val_f64(&rhs)),
                TokKind::Punct('<') => Value::Bool(val_f64(&lhs) < val_f64(&rhs)),
                TokKind::Punct('>') => Value::Bool(val_f64(&lhs) > val_f64(&rhs)),
                TokKind::Punct('+') => auto_val::add(lhs, rhs),
                TokKind::Punct('-') => auto_val::sub(lhs, rhs),
                TokKind::Punct('*') => auto_val::mul(lhs, rhs),
                TokKind::Punct('/') => {
                    if val_f64(&rhs) == 0.0 {
                        return Err(err("division by zero"));
                    }
                    auto_val::div(lhs, rhs)
                }
                TokKind::Punct('%') => {
                    if val_f64(&rhs) == 0.0 {
                        return Err(err("modulo by zero"));
                    }
                    auto_val::mod_(lhs, rhs)
                }
                _ => unreachable!(),
            };
        }
        Ok(lhs)
    }
}

fn val_f64(v: &Value) -> f64 {
    match v {
        Value::Int(i) => *i as f64,
        Value::Uint(u) => *u as f64,
        Value::I64(i) => *i as f64,
        Value::I8(i) => *i as f64,
        Value::U8(u) | Value::Byte(u) => *u as f64,
        Value::USize(u) => *u as f64,
        Value::Float(f) => *f,
        Value::Double(d) => *d,
        Value::Bool(b) => if *b { 1.0 } else { 0.0 },
        _ => 0.0,
    }
}

fn apply_items(
    items: &[Item],
    out: &mut ValNode,
    env: &mut HashMap<String, Value>,
    injected: &HashSet<String>,
) {
    for item in items {
        match item {
            Item::Pair(k, v) => {
                out.set_prop(k.as_str(), v.clone());
                if !injected.contains(k) {
                    env.insert(k.clone(), v.clone());
                }
            }
            Item::Binding(k, v) => {
                if !injected.contains(k) {
                    env.insert(k.clone(), v.clone());
                }
            }
            Item::Kid(node) => out.add_kid(node.clone()),
            Item::AnonBlock(inner) => apply_items(inner, out, env, injected),
            Item::Val(Value::Node(kid)) => out.add_kid((**kid).clone()),
            Item::Val(Value::Obj(obj)) => {
                for (k, v) in obj.iter() {
                    if let Some(name) = k.name() {
                        out.set_prop(name, v.clone());
                        if !injected.contains(name) {
                            env.insert(name.to_string(), v.clone());
                        }
                    }
                }
            }
            Item::Val(Value::Pair(k, v)) => {
                if let Some(name) = k.name() {
                    out.set_prop(name, (**v).clone());
                }
            }
            Item::Val(_) => {}
        }
    }
}

pub(crate) fn eval_config_surface(code: &str, args: &Obj) -> AutoResult<ValNode> {
    let mut env: HashMap<String, Value> = HashMap::new();
    env.insert("on".to_string(), Value::Bool(true));
    env.insert("off".to_string(), Value::Bool(false));
    let mut injected = HashSet::new();
    for (key, value) in args.iter() {
        let name = key
            .name()
            .map(|n| n.to_string())
            .unwrap_or_else(|| format!("{key:?}"));
        env.insert(name.clone(), value.clone());
        injected.insert(name);
    }
    let mut parser = SurfaceParser::new(code)?;
    let items = parser.parse_top_items(&mut env, &injected)?;
    let mut root = ValNode::new("root");
    apply_items(&items, &mut root, &mut env, &injected);
    Ok(root)
}

fn eval_atom_items(items: &[Item], top_bindings: &mut Obj, last: &mut Value) {
    for item in items {
        match item {
            Item::Pair(k, v) => {
                top_bindings.set(k.as_str(), v.clone());
                *last = Value::Nil;
            }
            Item::Binding(_, _) => {
                *last = Value::Nil;
            }
            Item::Kid(node) => {
                *last = Value::node(node.clone());
            }
            Item::AnonBlock(inner) => eval_atom_items(inner, top_bindings, last),
            Item::Val(v) => {
                *last = v.clone();
            }
        }
    }
}

pub(crate) fn eval_atom_surface(code: &str) -> auto_atom::AtomResult<auto_atom::Atom> {
    let mut env: HashMap<String, Value> = HashMap::new();
    env.insert("on".to_string(), Value::Bool(true));
    env.insert("off".to_string(), Value::Bool(false));
    let injected = HashSet::new();
    let mut parser = SurfaceParser::new(code)
        .map_err(|e| auto_atom::AtomError::ConversionFailed(e.to_string()))?;
    let items = parser
        .parse_top_items(&mut env, &injected)
        .map_err(|e| auto_atom::AtomError::ConversionFailed(e.to_string()))?;
    let mut top_bindings = Obj::new();
    let mut last = Value::Nil;
    eval_atom_items(&items, &mut top_bindings, &mut last);
    if matches!(last, Value::Nil) {
        if top_bindings.is_empty() {
            return Ok(auto_atom::Atom::Empty);
        }
        return Ok(auto_atom::Atom::Obj(top_bindings));
    }
    match last {
        Value::Array(a) => Ok(auto_atom::Atom::Array(a)),
        Value::Obj(o) => Ok(auto_atom::Atom::Obj(*o)),
        other => auto_atom::Atom::new(other),
    }
}
