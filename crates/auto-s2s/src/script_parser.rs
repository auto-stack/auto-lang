//! Standalone parser for the Auto script subset consumed by `auto-s2s` (PLAN-1319).
//!
//! Replaces direct dependency on `auto_lang_core::parser::Parser` inside
//! `auto-s2s` so non-UI consumers (`auto-man`, `auto-lang-ace-host`) depend
//! on `auto-s2s` without pulling `auto-lang-core`.

use auto_ast::ast::{
    Arg, Args, ArrayType, Body, Branch, Call, Closure, ClosureParam, Code, Expr, Fn, FnKind, For,
    GenericInstance, If, Iter, Key, Pair, Param, ParamMode, Range, SliceType, Stmt, Store,
    StoreKind, Try, Type, TypeDecl, Use, UseKind,
};
use auto_diagnostics::error::{AutoError, AutoResult};
use auto_val::Op;

#[derive(Debug, Clone, PartialEq, Eq)]
enum TokKind {
    Ident,
    IntLit,
    FloatLit,
    StrLit,
    CharLit,
    DotDot,
    DotDotEq,
    DotQuest,
    QuestDot,
    Arrow,
    FatArrow,
    NullCoal,
    EqEq,
    Neq,
    Le,
    Ge,
    AndAnd,
    OrOr,
    AddEq,
    SubEq,
    MulEq,
    DivEq,
    ModEq,
    Punct(char),
}

#[derive(Debug, Clone)]
struct Tok {
    kind: TokKind,
    text: String,
    line: usize,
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
        if ch == ' ' || ch == '\t' || ch == '\r' || ch == '\n' {
            if ch == '\n' {
                line += 1;
            }
            i += 1;
            continue;
        }
        // Line comment
        if ch == '/' && i + 1 < len && chars[i + 1] == '/' {
            i += 2;
            while i < len && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        // Block comment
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
        // String literal
        if ch == '"' {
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
                        other => decoded.push(other),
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
            });
            continue;
        }
        // Char literal
        if ch == '\'' {
            let start_line = line;
            i += 1;
            if i >= len {
                return Err(err(format!("line {start_line}: unclosed char literal")));
            }
            let val = if chars[i] == '\\' {
                i += 1;
                if i >= len {
                    return Err(err(format!("line {start_line}: unclosed char literal")));
                }
                let escaped = match chars[i] {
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
                escaped
            } else {
                let c = chars[i];
                i += 1;
                c
            };
            if i >= len || chars[i] != '\'' {
                return Err(err(format!("line {start_line}: expected closing `'`")));
            }
            i += 1;
            out.push(Tok {
                kind: TokKind::CharLit,
                text: val.to_string(),
                line: start_line,
            });
            continue;
        }
        // Numbers
        if ch.is_ascii_digit() {
            let start = i;
            let mut is_float = false;
            while i < len && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            if i < len
                && chars[i] == '.'
                && i + 1 < len
                && chars[i + 1].is_ascii_digit()
                && !(i + 1 < len && chars[i + 1] == '.')
            {
                is_float = true;
                i += 1;
                while i < len && (chars[i].is_ascii_digit() || chars[i] == '_') {
                    i += 1;
                }
            }
            if i < len && (chars[i] == 'e' || chars[i] == 'E') {
                is_float = true;
                i += 1;
                if i < len && (chars[i] == '+' || chars[i] == '-') {
                    i += 1;
                }
                while i < len && chars[i].is_ascii_digit() {
                    i += 1;
                }
            }
            let text: String = chars[start..i].iter().collect();
            out.push(Tok {
                kind: if is_float {
                    TokKind::FloatLit
                } else {
                    TokKind::IntLit
                },
                text,
                line,
            });
            continue;
        }
        // Identifiers / keywords
        if ch.is_ascii_alphabetic() || ch == '_' {
            let start = i;
            i += 1;
            while i < len && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let text: String = chars[start..i].iter().collect();
            out.push(Tok {
                kind: TokKind::Ident,
                text,
                line,
            });
            continue;
        }
        // Multi-char operators
        let next = chars.get(i + 1).copied();
        let next2 = chars.get(i + 2).copied();
        if ch == '.' && next == Some('.') && next2 == Some('=') {
            out.push(Tok { kind: TokKind::DotDotEq, text: "..=".into(), line });
            i += 3;
            continue;
        }
        let two = next.map(|n| (ch, n));
        let multi = match two {
            Some(('.', '.')) => Some((TokKind::DotDot, "..")),
            Some(('.', '?')) => Some((TokKind::DotQuest, ".?")),
            Some(('?', '.')) => Some((TokKind::QuestDot, "?.")),
            Some(('-', '>')) => Some((TokKind::Arrow, "->")),
            Some(('=', '>')) => Some((TokKind::FatArrow, "=>")),
            Some(('?', '?')) => Some((TokKind::NullCoal, "??")),
            Some(('=', '=')) => Some((TokKind::EqEq, "==")),
            Some(('!', '=')) => Some((TokKind::Neq, "!=")),
            Some(('<', '=')) => Some((TokKind::Le, "<=")),
            Some(('>', '=')) => Some((TokKind::Ge, ">=")),
            Some(('&', '&')) => Some((TokKind::AndAnd, "&&")),
            Some(('|', '|')) => Some((TokKind::OrOr, "||")),
            Some(('+', '=')) => Some((TokKind::AddEq, "+=")),
            Some(('-', '=')) => Some((TokKind::SubEq, "-=")),
            Some(('*', '=')) => Some((TokKind::MulEq, "*=")),
            Some(('/', '=')) => Some((TokKind::DivEq, "/=")),
            Some(('%', '=')) => Some((TokKind::ModEq, "%=")),
            _ => None,
        };
        if let Some((kind, s)) = multi {
            out.push(Tok { kind, text: s.into(), line });
            i += 2;
            continue;
        }
        out.push(Tok {
            kind: TokKind::Punct(ch),
            text: ch.to_string(),
            line,
        });
        i += 1;
    }
    Ok(out)
}

struct ScriptParser {
    tokens: Vec<Tok>,
    pos: usize,
}

impl ScriptParser {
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

    fn cur_line(&self) -> usize {
        self.peek()
            .map(|t| t.line)
            .or_else(|| self.tokens.last().map(|t| t.line))
            .unwrap_or(1)
    }

    fn is_kw(&self, kw: &str) -> bool {
        matches!(self.peek(), Some(t) if t.kind == TokKind::Ident && t.text == kw)
    }

    fn is_punct(&self, ch: char) -> bool {
        matches!(self.peek(), Some(t) if t.kind == TokKind::Punct(ch))
    }

    fn eat_semicolons(&mut self) {
        while self.is_punct(';') {
            self.advance();
        }
    }

    fn expect_punct(&mut self, ch: char) -> AutoResult<Tok> {
        match self.advance() {
            Some(t) if t.kind == TokKind::Punct(ch) => Ok(t),
            Some(t) => Err(err(format!("line {}: expected `{ch}`, found `{}`", t.line, t.text))),
            None => Err(err(format!("expected `{ch}`, found EOF"))),
        }
    }

    fn expect_ident(&mut self, what: &str) -> AutoResult<String> {
        match self.advance() {
            Some(t) if t.kind == TokKind::Ident => Ok(t.text),
            Some(t) => Err(err(format!("line {}: expected {what}, found `{}`", t.line, t.text))),
            None => Err(err(format!("expected {what}, found EOF"))),
        }
    }

    fn parse_code(&mut self) -> AutoResult<Code> {
        let mut code = Code::new();
        self.eat_semicolons();
        while let Some(tok) = self.peek() {
            let line = tok.line;
            let stmt = self.parse_stmt()?;
            code.stmts.push(stmt);
            code.source_lines.push(line);
            self.eat_semicolons();
        }
        Ok(code)
    }

    fn parse_body(&mut self) -> AutoResult<Body> {
        self.expect_punct('{')?;
        let mut stmts = Vec::new();
        let mut source_lines = Vec::new();
        self.eat_semicolons();
        while !self.is_punct('}') {
            if self.peek().is_none() {
                return Err(err(format!("line {}: unclosed `{{`", self.cur_line())));
            }
            let line = self.cur_line();
            let stmt = self.parse_stmt()?;
            stmts.push(stmt);
            source_lines.push(line);
            self.eat_semicolons();
        }
        self.expect_punct('}')?;
        Ok(Body {
            stmts,
            has_new_line: !source_lines.is_empty(),
            source_lines,
        })
    }

    fn parse_stmt(&mut self) -> AutoResult<Stmt> {
        if self.is_kw("use") {
            return Ok(Stmt::Use(self.parse_use()?));
        }
        if self.is_kw("fn") {
            return Ok(Stmt::Fn(self.parse_fn()?));
        }
        if self.is_kw("var") || self.is_kw("let") || self.is_kw("const") || self.is_kw("shared") {
            return Ok(Stmt::Store(self.parse_store()?));
        }
        if self.is_kw("return") {
            self.advance();
            let e = if self.is_punct('}') || self.is_punct(';') || self.peek().is_none() {
                Expr::Nil
            } else {
                self.parse_expr()?
            };
            return Ok(Stmt::Return(Box::new(e)));
        }
        if self.is_kw("break") {
            self.advance();
            return Ok(Stmt::Break);
        }
        if self.is_kw("continue") {
            self.advance();
            return Ok(Stmt::Continue);
        }
        if self.is_kw("if") {
            return Ok(Stmt::If(self.parse_if()?));
        }
        if self.is_kw("for") {
            return Ok(Stmt::For(self.parse_for()?));
        }
        if self.is_kw("while") {
            return Ok(Stmt::For(self.parse_while()?));
        }
        if self.is_kw("try") {
            return Ok(Stmt::Try(self.parse_try()?));
        }
        if self.is_kw("with") {
            return self.parse_with();
        }
        if self.is_punct('{') {
            return Ok(Stmt::Block(self.parse_body()?));
        }
        Ok(Stmt::Expr(self.parse_expr()?))
    }

    fn parse_use(&mut self) -> AutoResult<Use> {
        self.advance(); // `use`
        let kind = if self.is_punct('.') {
            self.advance();
            match self.expect_ident("use flavor")?.as_str() {
                "py" => UseKind::Py,
                "rs" | "rust" => UseKind::Rust,
                "c" => UseKind::C,
                other => return Err(err(format!("unknown use kind `{other}`"))),
            }
        } else {
            UseKind::Auto
        };
        let mut paths = Vec::new();
        paths.push(self.expect_ident("module name")?.into());
        while self.is_punct('.') {
            self.advance();
            paths.push(self.expect_ident("module path segment")?.into());
        }
        let mut items = Vec::new();
        if self.is_punct(':') {
            self.advance();
            loop {
                items.push(self.expect_ident("import item")?.into());
                if self.is_punct(',') {
                    self.advance();
                } else {
                    break;
                }
            }
        }
        Ok(Use {
            kind,
            module_path: None,
            paths,
            items,
            is_pub: false,
            is_wildcard: false,
        })
    }

    fn parse_fn(&mut self) -> AutoResult<Fn> {
        self.advance(); // `fn`
        let name = self.expect_ident("function name")?;
        self.expect_punct('(')?;
        let mut params = Vec::new();
        while !self.is_punct(')') {
            if self.peek().is_none() {
                return Err(err("unclosed parameter list `(`"));
            }
            let pname = self.expect_ident("parameter name")?;
            if self.is_punct(':') {
                self.advance();
            }
            let pty = if !self.is_punct(',') && !self.is_punct(')') {
                self.parse_type()?
            } else {
                Type::Unknown
            };
            params.push(Param {
                name: pname.into(),
                ty: pty,
                default: None,
                mode: ParamMode::View,
                destructure: None,
            });
            if self.is_punct(',') {
                self.advance();
            } else if !self.is_punct(')') {
                return Err(err(format!(
                    "line {}: expected `,` or `)` in params",
                    self.cur_line()
                )));
            }
        }
        self.expect_punct(')')?;
        let ret = if matches!(self.peek().map(|t| &t.kind), Some(TokKind::Arrow)) {
            self.advance();
            self.parse_type()?
        } else if !self.is_punct('{') {
            self.parse_type()?
        } else {
            Type::Void
        };
        let body = self.parse_body()?;
        Ok(Fn {
            kind: FnKind::Function,
            name: name.into(),
            parent: None,
            params,
            body,
            ret,
            ret_name: None,
            is_static: false,
            is_pub: false,
            is_mut: false,
            is_test: false,
            type_params: Vec::new(),
            const_params: Vec::new(),
            doc: None,
            span: None,
            api_attrs: None,
            attrs: Vec::new(),
            export_abi: None,
        })
    }

    fn parse_store(&mut self) -> AutoResult<Store> {
        let kw = self.expect_ident("store keyword")?;
        let kind = match kw.as_str() {
            "let" => StoreKind::Let,
            "var" => StoreKind::Var,
            "const" => StoreKind::Const,
            "shared" => StoreKind::Shared,
            _ => unreachable!(),
        };
        let name = self.expect_ident("variable name")?;
        let ty = if self.is_punct(':') {
            self.advance();
            self.parse_type()?
        } else {
            Type::Unknown
        };
        self.expect_punct('=')?;
        let expr = self.parse_expr()?;
        Ok(Store {
            kind,
            name: name.into(),
            ty,
            expr,
            attrs: Vec::new(),
            is_pub: false,
        })
    }

    fn parse_if(&mut self) -> AutoResult<If> {
        self.advance(); // `if`
        let cond = self.parse_expr_no_struct_brace()?;
        let body = self.parse_body()?;
        let mut branches = vec![Branch { cond, body }];
        let mut else_ = None;
        while self.is_kw("else") {
            self.advance();
            if self.is_kw("if") {
                self.advance();
                let cond = self.parse_expr_no_struct_brace()?;
                let body = self.parse_body()?;
                branches.push(Branch { cond, body });
            } else {
                else_ = Some(self.parse_body()?);
                break;
            }
        }
        Ok(If { branches, else_ })
    }

    fn parse_for(&mut self) -> AutoResult<For> {
        self.advance(); // `for`
        // `for i, x in expr { ... }` / `for x in expr { ... }` / `for cond { ... }`
        let is_named_in = matches!(
            (self.peek().map(|t| &t.kind), self.peek_n(1).map(|t| (&t.kind, t.text.as_str()))),
            (Some(TokKind::Ident), Some((TokKind::Ident, "in")))
        );
        let is_indexed_in = matches!(
            (
                self.peek().map(|t| &t.kind),
                self.peek_n(1).map(|t| &t.kind),
                self.peek_n(2).map(|t| &t.kind),
                self.peek_n(3).map(|t| (&t.kind, t.text.as_str())),
            ),
            (
                Some(TokKind::Ident),
                Some(TokKind::Punct(',')),
                Some(TokKind::Ident),
                Some((TokKind::Ident, "in")),
            )
        );
        let (iter, range) = if is_indexed_in {
            let ix = self.expect_ident("index var")?;
            self.expect_punct(',')?;
            let it = self.expect_ident("item var")?;
            self.expect_ident("`in`")?;
            let r = self.parse_expr_no_struct_brace()?;
            (Iter::Indexed(ix.into(), it.into()), r)
        } else if is_named_in {
            let it = self.expect_ident("loop var")?;
            self.expect_ident("`in`")?;
            let r = self.parse_expr_no_struct_brace()?;
            (Iter::Named(it.into()), r)
        } else {
            let cond = self.parse_expr_no_struct_brace()?;
            (Iter::Cond, cond)
        };
        let body = self.parse_body()?;
        Ok(For {
            iter,
            range,
            body,
            new_line: true,
            init: None,
        })
    }

    fn parse_while(&mut self) -> AutoResult<For> {
        self.advance(); // `while`
        let had_paren = if self.is_punct('(') {
            self.advance();
            true
        } else {
            false
        };
        let cond = self.parse_expr_no_struct_brace()?;
        if had_paren {
            self.expect_punct(')')?;
        }
        let body = self.parse_body()?;
        Ok(For {
            iter: Iter::Cond,
            range: cond,
            body,
            new_line: true,
            init: None,
        })
    }

    fn parse_try(&mut self) -> AutoResult<Try> {
        self.advance(); // `try`
        let body = self.parse_body()?;
        let (catch_param, catch_body) = if self.is_kw("catch") {
            self.advance();
            let param = if self.is_punct('(') {
                self.advance();
                let p = if !self.is_punct(')') {
                    Some(self.expect_ident("catch binding")?)
                } else {
                    None
                };
                self.expect_punct(')')?;
                p
            } else if matches!(self.peek().map(|t| &t.kind), Some(TokKind::Ident)) {
                Some(self.expect_ident("catch binding")?)
            } else {
                None
            };
            (param, self.parse_body()?)
        } else {
            (None, Body::new())
        };
        let finally_body = if self.is_kw("finally") {
            self.advance();
            Some(self.parse_body()?)
        } else {
            None
        };
        Ok(Try {
            body,
            catch_param,
            catch_body,
            finally_body,
            new_line: true,
        })
    }

    fn parse_with(&mut self) -> AutoResult<Stmt> {
        self.advance(); // `with`
        let ctx = self.parse_expr_no_struct_brace()?;
        let binding = if self.is_kw("as") {
            self.advance();
            Some(self.expect_ident("with-as binding")?)
        } else {
            None
        };
        let body = self.parse_body()?;
        match binding {
            None => {
                let closure = Closure {
                    params: vec![],
                    ret: None,
                    body: Box::new(Expr::Block(body)),
                    is_move: false,
                };
                Ok(Stmt::Expr(Expr::Call(Call {
                    name: Box::new(Expr::Ident("py_with".into())),
                    args: Args {
                        args: vec![Arg::Pos(ctx), Arg::Pos(Expr::Closure(closure))],
                    },
                    ret: Type::Unknown,
                    type_args: Vec::new(),
                    generic_args: Vec::new(),
                    pos: None,
                })))
            }
            Some(name) => {
                let mk_store = |n: &str, e: Expr| {
                    Stmt::Store(Store {
                        kind: StoreKind::Var,
                        name: n.into(),
                        ty: Type::Unknown,
                        expr: e,
                        attrs: Vec::new(),
                        is_pub: false,
                    })
                };
                let mk_bridge = |n: &str, arg: Expr| {
                    Expr::Call(Call {
                        name: Box::new(Expr::Ident(n.into())),
                        args: Args { args: vec![Arg::Pos(arg)] },
                        ret: Type::Unknown,
                        type_args: Vec::new(),
                        generic_args: Vec::new(),
                        pos: None,
                    })
                };
                let exit_call = || Stmt::Expr(mk_bridge("py_exit", Expr::Ident("__w".into())));
                let try_stmt = Stmt::Try(Try {
                    body,
                    catch_param: Some("__we".to_string()),
                    catch_body: Body {
                        stmts: vec![
                            exit_call(),
                            Stmt::Expr(mk_bridge("py_raise", Expr::Ident("__we".into()))),
                        ],
                        has_new_line: true,
                        source_lines: Vec::new(),
                    },
                    finally_body: Some(Body {
                        stmts: vec![exit_call()],
                        has_new_line: true,
                        source_lines: Vec::new(),
                    }),
                    new_line: true,
                });
                Ok(Stmt::Expr(Expr::Block(Body {
                    stmts: vec![
                        mk_store("__w", ctx),
                        mk_store(&name, mk_bridge("py_enter", Expr::Ident("__w".into()))),
                        try_stmt,
                    ],
                    has_new_line: true,
                    source_lines: Vec::new(),
                })))
            }
        }
    }

    fn parse_type(&mut self) -> AutoResult<Type> {
        if self.is_punct('?') {
            self.advance();
            return Ok(Type::Option(Box::new(self.parse_type()?)));
        }
        if self.is_punct('!') {
            self.advance();
            return Ok(Type::Result(Box::new(self.parse_type()?)));
        }
        if self.is_punct('~') {
            self.advance();
            let inner = self.parse_type()?;
            return Ok(Type::GenericInstance(GenericInstance {
                base_name: "Future".into(),
                args: vec![inner],
                source: None,
            }));
        }
        if self.is_punct('[') {
            self.advance();
            if self.is_punct(']') {
                self.advance();
                let elem = self.parse_type()?;
                return Ok(Type::Slice(SliceType { elem: Box::new(elem) }));
            }
            let len_tok = self.advance().ok_or_else(|| err("expected array len"))?;
            let len: usize = len_tok
                .text
                .parse()
                .map_err(|_| err(format!("invalid array size `{}`", len_tok.text)))?;
            self.expect_punct(']')?;
            let elem = self.parse_type()?;
            return Ok(Type::Array(ArrayType {
                elem: Box::new(elem),
                len,
            }));
        }
        let name = self.expect_ident("type name")?;
        if (name == "List" || name == "Map" || name == "Future" || name == "str")
            && self.is_punct('(')
            && name == "str"
        {
            self.advance();
            let n_tok = self.advance().ok_or_else(|| err("expected str length"))?;
            let n: usize = n_tok
                .text
                .parse()
                .map_err(|_| err(format!("invalid str length `{}`", n_tok.text)))?;
            self.expect_punct(')')?;
            return Ok(Type::StrFixed(n));
        }
        if self.is_punct('<') {
            self.advance();
            let mut args = Vec::new();
            while !self.is_punct('>') {
                args.push(self.parse_type()?);
                if self.is_punct(',') {
                    self.advance();
                } else {
                    break;
                }
            }
            self.expect_punct('>')?;
            return Ok(match name.as_str() {
                "List" if args.len() == 1 => Type::List(Box::new(args.remove(0))),
                "Map" if args.len() == 2 => {
                    let k = args.remove(0);
                    let v = args.remove(0);
                    Type::Map(Box::new(k), Box::new(v))
                }
                _ => Type::GenericInstance(GenericInstance {
                    base_name: name.into(),
                    args,
                    source: None,
                }),
            });
        }
        Ok(match name.as_str() {
            "byte" => Type::Byte,
            "int" => Type::Int,
            "uint" => Type::Uint,
            "usize" => Type::USize,
            "i64" => Type::I64,
            "u64" => Type::U64,
            "float" => Type::Float,
            "double" => Type::Double,
            "bool" => Type::Bool,
            "char" => Type::Char,
            "str" => Type::StrSlice,
            "Str" => Type::StrOwned,
            "cstr" => Type::CStrLit,
            "void" => Type::Void,
            other => Type::User(TypeDecl::builtin(other)),
        })
    }

    fn parse_expr(&mut self) -> AutoResult<Expr> {
        self.expr_pratt(0)
    }

    fn parse_expr_no_struct_brace(&mut self) -> AutoResult<Expr> {
        self.expr_pratt(0)
    }

    fn is_closure_paren(&self) -> bool {
        if !self.is_punct('(') {
            return false;
        }
        let mut idx = self.pos + 1;
        while let Some(t) = self.tokens.get(idx) {
            if t.kind == TokKind::Punct(')') {
                return matches!(
                    self.tokens.get(idx + 1).map(|n| &n.kind),
                    Some(TokKind::FatArrow)
                );
            }
            if t.kind == TokKind::Ident || t.kind == TokKind::Punct(',') {
                idx += 1;
                continue;
            }
            return false;
        }
        false
    }

    fn is_range_terminator(&self) -> bool {
        matches!(
            self.peek().map(|t| &t.kind),
            None | Some(TokKind::Punct(']'))
                | Some(TokKind::Punct(')'))
                | Some(TokKind::Punct(','))
                | Some(TokKind::Punct(';'))
                | Some(TokKind::Punct('}'))
        )
    }

    fn parse_closure_body(&mut self) -> AutoResult<Box<Expr>> {
        if self.is_punct('{') {
            Ok(Box::new(Expr::Block(self.parse_body()?)))
        } else {
            Ok(Box::new(self.expr_pratt(0)?))
        }
    }

    fn parse_primary(&mut self) -> AutoResult<Expr> {
        if self.is_kw("move")
            && (matches!(
                self.peek_n(1).map(|t| &t.kind),
                Some(TokKind::Punct('(')) | Some(TokKind::Ident)
            ))
        {
            // Look for `move (...) =>` or `move x =>`
            self.advance();
            let mut inner = self.parse_primary()?;
            if let Expr::Closure(ref mut c) = inner {
                c.is_move = true;
                return Ok(inner);
            }
            return Ok(Expr::Move(Box::new(inner)));
        }
        if self.is_closure_paren() {
            self.advance(); // `(`
            let mut params = Vec::new();
            while !self.is_punct(')') {
                let p = self.expect_ident("closure param")?;
                params.push(ClosureParam::new(p.into(), None));
                if self.is_punct(',') {
                    self.advance();
                } else {
                    break;
                }
            }
            self.expect_punct(')')?;
            match self.advance() {
                Some(t) if t.kind == TokKind::FatArrow => {}
                _ => return Err(err("expected `=>` in closure")),
            }
            let body = self.parse_closure_body()?;
            return Ok(Expr::Closure(Closure {
                params,
                ret: None,
                body,
                is_move: false,
            }));
        }
        if self.is_kw("if") {
            return Ok(Expr::If(self.parse_if()?));
        }
        if matches!(self.peek().map(|t| &t.kind), Some(TokKind::DotDot | TokKind::DotDotEq)) {
            let eq = matches!(self.advance().unwrap().kind, TokKind::DotDotEq);
            let end = if self.is_range_terminator() {
                Expr::Null
            } else {
                self.expr_pratt(8)?
            };
            return Ok(Expr::Range(Range {
                start: Box::new(Expr::Null),
                end: Box::new(end),
                eq,
            }));
        }
        let tok = self.advance().ok_or_else(|| err("unexpected EOF in expr"))?;
        match tok.kind {
            TokKind::IntLit => {
                let clean = tok.text.replace('_', "");
                if let Ok(v) = clean.parse::<i32>() {
                    Ok(Expr::Int(v))
                } else if let Ok(v) = clean.parse::<i64>() {
                    Ok(Expr::I64(v))
                } else {
                    Err(err(format!("line {}: invalid int `{}`", tok.line, tok.text)))
                }
            }
            TokKind::FloatLit => {
                let clean = tok.text.replace('_', "");
                let v: f64 = clean
                    .parse()
                    .map_err(|_| err(format!("line {}: invalid float `{}`", tok.line, tok.text)))?;
                Ok(Expr::Float(v, tok.text.into()))
            }
            TokKind::StrLit => Ok(Expr::Str(tok.text.into())),
            TokKind::CharLit => {
                let c = tok.text.chars().next().unwrap_or('\0');
                Ok(Expr::Char(c))
            }
            TokKind::Ident => {
                if matches!(self.peek().map(|t| &t.kind), Some(TokKind::FatArrow)) {
                    self.advance();
                    let body = self.parse_closure_body()?;
                    return Ok(Expr::Closure(Closure {
                        params: vec![ClosureParam::new(tok.text.into(), None)],
                        ret: None,
                        body,
                        is_move: false,
                    }));
                }
                match tok.text.as_str() {
                    "true" => Ok(Expr::Bool(true)),
                    "false" => Ok(Expr::Bool(false)),
                    "null" => Ok(Expr::Null),
                    "nil" => Ok(Expr::Nil),
                    "None" => Ok(Expr::None),
                    "Some" if self.is_punct('(') => {
                        self.advance();
                        let inner = self.expr_pratt(0)?;
                        self.expect_punct(')')?;
                        Ok(Expr::Some(Box::new(inner)))
                    }
                    "Ok" if self.is_punct('(') => {
                        self.advance();
                        let inner = self.expr_pratt(0)?;
                        self.expect_punct(')')?;
                        Ok(Expr::Ok(Box::new(inner)))
                    }
                    "Err" if self.is_punct('(') => {
                        self.advance();
                        let inner = self.expr_pratt(0)?;
                        self.expect_punct(')')?;
                        Ok(Expr::Err(Box::new(inner)))
                    }
                    _ => Ok(Expr::Ident(tok.text.into())),
                }
            }
            TokKind::Punct('(') => {
                let inner = self.expr_pratt(0)?;
                self.expect_punct(')')?;
                Ok(inner)
            }
            TokKind::Punct('[') => {
                let mut elems = Vec::new();
                while !self.is_punct(']') {
                    if self.peek().is_none() {
                        return Err(err("unclosed `[`"));
                    }
                    elems.push(self.expr_pratt(0)?);
                    if self.is_punct(',') {
                        self.advance();
                    } else {
                        break;
                    }
                }
                self.expect_punct(']')?;
                Ok(Expr::Array(elems))
            }
            TokKind::Punct('{') => {
                let mut pairs = Vec::new();
                while !self.is_punct('}') {
                    if self.peek().is_none() {
                        return Err(err("unclosed `{`"));
                    }
                    let ktok = self.advance().ok_or_else(|| err("expected object key"))?;
                    let key = match ktok.kind {
                        TokKind::Ident => Key::NamedKey(ktok.text.into()),
                        TokKind::StrLit => Key::StrKey(ktok.text.into()),
                        TokKind::IntLit => Key::IntKey(ktok.text.parse().unwrap_or(0)),
                        _ => return Err(err(format!("line {}: invalid object key `{}`", ktok.line, ktok.text))),
                    };
                    self.expect_punct(':')?;
                    let value = self.expr_pratt(0)?;
                    pairs.push(Pair {
                        key,
                        value: Box::new(value),
                    });
                    if self.is_punct(',') {
                        self.advance();
                    } else {
                        break;
                    }
                }
                self.expect_punct('}')?;
                Ok(Expr::Object(pairs))
            }
            TokKind::Punct('-') => Ok(Expr::Unary(Op::Sub, Box::new(self.expr_pratt(13)?))),
            TokKind::Punct('!') => Ok(Expr::Unary(Op::Not, Box::new(self.expr_pratt(13)?))),
            other => Err(err(format!(
                "line {}: unexpected token `{}` ({other:?}) in expr",
                tok.line, tok.text
            ))),
        }
    }

    fn infix_bp(tok: &Tok) -> Option<(u8, u8)> {
        match &tok.kind {
            TokKind::Punct('=')
            | TokKind::AddEq
            | TokKind::SubEq
            | TokKind::MulEq
            | TokKind::DivEq
            | TokKind::ModEq => Some((2, 1)),
            TokKind::OrOr => Some((3, 4)),
            TokKind::AndAnd => Some((5, 6)),
            TokKind::NullCoal => Some((7, 8)),
            TokKind::EqEq
            | TokKind::Neq
            | TokKind::Le
            | TokKind::Ge
            | TokKind::Punct('<')
            | TokKind::Punct('>') => Some((9, 10)),
            TokKind::Ident if tok.text == "in" => Some((9, 10)),
            TokKind::DotDot | TokKind::DotDotEq => Some((12, 11)), // right-associative for a..b..c
            TokKind::Punct('+') | TokKind::Punct('-') => Some((13, 14)),
            TokKind::Punct('*') | TokKind::Punct('/') | TokKind::Punct('%') => Some((15, 16)),
            _ => None,
        }
    }

    fn expr_pratt(&mut self, min_bp: u8) -> AutoResult<Expr> {
        let mut lhs = self.parse_primary()?;
        loop {
            // Postfix operators (precedence higher than any binary op)
            match self.peek().map(|t| &t.kind) {
                Some(TokKind::DotQuest | TokKind::QuestDot) => {
                    self.advance();
                    if self.is_punct('(') {
                        self.advance();
                        let fallback = self.expr_pratt(0)?;
                        self.expect_punct(')')?;
                        lhs = Expr::NullCoalesce(Box::new(lhs), Box::new(fallback));
                    } else {
                        lhs = Expr::ErrorPropagate(Box::new(lhs));
                    }
                    continue;
                }
                Some(TokKind::Punct('.')) => {
                    self.advance();
                    let field = self.expect_ident("field or method name")?;
                    if field == "wait" && !self.is_punct('(') && !self.is_punct('=') {
                        lhs = Expr::Await {
                            expr: Box::new(lhs),
                            property: true,
                        };
                    } else if field == "move" && !self.is_punct('(') {
                        lhs = Expr::Move(Box::new(lhs));
                    } else if field == "to" && self.is_punct('(') {
                        self.advance();
                        let target_type = self.parse_type()?;
                        self.expect_punct(')')?;
                        lhs = Expr::To {
                            expr: Box::new(lhs),
                            target_type,
                        };
                    } else if field == "as" && self.is_punct('(') {
                        self.advance();
                        let target_type = self.parse_type()?;
                        self.expect_punct(')')?;
                        lhs = Expr::Cast {
                            expr: Box::new(lhs),
                            target_type,
                        };
                    } else {
                        lhs = Expr::Dot(Box::new(lhs), field.into());
                    }
                    continue;
                }
                Some(TokKind::Punct('(')) => {
                    self.advance();
                    let mut args = Vec::new();
                    while !self.is_punct(')') {
                        if self.peek().is_none() {
                            return Err(err("unclosed `(` in call"));
                        }
                        if matches!(
                            (self.peek().map(|t| &t.kind), self.peek_n(1).map(|t| &t.kind)),
                            (Some(TokKind::Ident), Some(TokKind::Punct(':')))
                        ) {
                            let k = self.expect_ident("arg name")?;
                            self.expect_punct(':')?;
                            let v = self.expr_pratt(0)?;
                            args.push(Arg::Pair(k.into(), v));
                        } else {
                            args.push(Arg::Pos(self.expr_pratt(0)?));
                        }
                        if self.is_punct(',') {
                            self.advance();
                        } else {
                            break;
                        }
                    }
                    self.expect_punct(')')?;
                    lhs = Expr::Call(Call {
                        name: Box::new(lhs),
                        args: Args { args },
                        ret: Type::Unknown,
                        type_args: Vec::new(),
                        generic_args: Vec::new(),
                        pos: None,
                    });
                    continue;
                }
                Some(TokKind::Punct('[')) => {
                    self.advance();
                    let idx = self.expr_pratt(0)?;
                    self.expect_punct(']')?;
                    lhs = Expr::Index(Box::new(lhs), Box::new(idx));
                    continue;
                }
                _ => {}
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

            if matches!(tok.kind, TokKind::DotDot | TokKind::DotDotEq) {
                let eq = tok.kind == TokKind::DotDotEq;
                let end = if self.is_range_terminator() {
                    Expr::Null
                } else {
                    self.expr_pratt(r_bp)?
                };
                lhs = Expr::Range(Range {
                    start: Box::new(lhs),
                    end: Box::new(end),
                    eq,
                });
                continue;
            }
            if tok.kind == TokKind::NullCoal {
                let rhs = self.expr_pratt(r_bp)?;
                lhs = Expr::NullCoalesce(Box::new(lhs), Box::new(rhs));
                continue;
            }
            let op = match tok.kind {
                TokKind::Punct('=') => Op::Asn,
                TokKind::AddEq => Op::AddEq,
                TokKind::SubEq => Op::SubEq,
                TokKind::MulEq => Op::MulEq,
                TokKind::DivEq => Op::DivEq,
                TokKind::ModEq => Op::ModEq,
                TokKind::OrOr => Op::Or,
                TokKind::AndAnd => Op::And,
                TokKind::EqEq => Op::Eq,
                TokKind::Neq => Op::Neq,
                TokKind::Le => Op::Le,
                TokKind::Ge => Op::Ge,
                TokKind::Punct('<') => Op::Lt,
                TokKind::Punct('>') => Op::Gt,
                TokKind::Ident if tok.text == "in" => Op::In,
                TokKind::Punct('+') => Op::Add,
                TokKind::Punct('-') => Op::Sub,
                TokKind::Punct('*') => Op::Mul,
                TokKind::Punct('/') => Op::Div,
                TokKind::Punct('%') => Op::Mod,
                _ => unreachable!(),
            };
            let rhs = self.expr_pratt(r_bp)?;
            lhs = Expr::Bina(Box::new(lhs), op, Box::new(rhs));
        }
        Ok(lhs)
    }
}

pub fn parse_code(src: &str) -> AutoResult<Code> {
    ScriptParser::new(src)?.parse_code()
}
