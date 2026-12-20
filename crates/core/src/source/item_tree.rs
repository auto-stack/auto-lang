//! Phase 2 (`SP2-B`): Tier A module declaration skeleton scanner
//! ([`ModuleItemTree`]), body-skipping handler slicer, and order-independent
//! incremental package export / negative-dependency index
//! ([`IncrementalPackageIndex`]).
//!
//! ZERO new crate dependencies, ZERO `unsafe`, and ZERO statement-body parsing:
//! braces `{ ... }` for function bodies, component `model`/`msg`/`view`
//! blocks, and individual `on { .Msg -> { ... } }` handler arms are sliced with
//! exact byte spans and SHA-256 content hashes while respecting `//` comments,
//! `/* ... */` block comments, `"..."` strings, `'...'` chars, and nested
//! `f"...${ ... }..."` interpolations.

use crate::atom_text::{Diagnostic, Span, Stage};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

/// Byte range relative to the module's original UTF-8 source text.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct LocalSpan {
    pub start: usize,
    pub end: usize,
}

impl LocalSpan {
    pub fn slice<'a>(&self, source: &'a str) -> &'a str {
        let s = self.start.min(source.len());
        let e = self.end.min(source.len()).max(s);
        &source[s..e]
    }
}

impl From<LocalSpan> for Span {
    fn from(s: LocalSpan) -> Self {
        Span {
            start: s.start,
            end: s.end,
        }
    }
}

/// Deterministic SHA-256 content digest for signatures, declarations, and sliced bodies.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ContentHash(pub [u8; 32]);

impl ContentHash {
    pub fn to_hex(&self) -> String {
        let mut out = String::with_capacity(64);
        for b in &self.0 {
            out.push_str(&format!("{b:02x}"));
        }
        out
    }
}

impl fmt::Display for ContentHash {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.to_hex())
    }
}

/// Compute SHA-256 digest of arbitrary bytes (FIPS 180-4, zero external dependencies).
pub fn sha256(data: &[u8]) -> ContentHash {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity((data.len() + 9 + 63) & !63);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            let off = i * 4;
            w[i] = u32::from_be_bytes([chunk[off], chunk[off + 1], chunk[off + 2], chunk[off + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut digest = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        digest[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    ContentHash(digest)
}

/// An unparsed `{ ... }` (or single-line expression) body slice with its content digest.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BodySlice {
    pub span: LocalSpan,
    pub hash: ContentHash,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct UseSkeleton {
    pub is_pub: bool,
    pub module_path: Vec<String>,
    pub symbols: Vec<String>,
    pub alias: Option<String>,
    pub span: LocalSpan,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FnSkeleton {
    pub name: String,
    pub is_pub: bool,
    pub is_static: bool,
    pub header_span: LocalSpan,
    pub header_hash: ContentHash,
    pub body: Option<BodySlice>,
    pub full_span: LocalSpan,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct TypeSkeleton {
    pub name: String,
    pub is_pub: bool,
    pub head_span: LocalSpan,
    pub header_hash: ContentHash,
    pub body: Option<BodySlice>,
    pub methods: Vec<FnSkeleton>,
    pub full_span: LocalSpan,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EnumSkeleton {
    pub name: String,
    pub is_pub: bool,
    pub head_span: LocalSpan,
    pub header_hash: ContentHash,
    pub body: Option<BodySlice>,
    pub full_span: LocalSpan,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SpecSkeleton {
    pub name: String,
    pub is_pub: bool,
    pub head_span: LocalSpan,
    pub header_hash: ContentHash,
    pub body: Option<BodySlice>,
    pub full_span: LocalSpan,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ExtSkeleton {
    pub target: String,
    pub spec: Option<String>,
    pub head_span: LocalSpan,
    pub header_hash: ContentHash,
    pub body: BodySlice,
    pub methods: Vec<FnSkeleton>,
    pub full_span: LocalSpan,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct GlobalSkeleton {
    pub name: String,
    pub mutable: bool,
    pub is_pub: bool,
    pub span: LocalSpan,
    pub content_hash: ContentHash,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum StyleDefKind {
    Literal(String),
    Alias(String),
    Template {
        params: Vec<(String, Option<String>)>,
        template: String,
    },
    Call {
        callee: String,
        args_text: String,
    },
    Opaque,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StyleSkeleton {
    pub name: String,
    pub is_pub: bool,
    pub span: LocalSpan,
    pub content_hash: ContentHash,
    pub def: StyleDefKind,
}

/// One sliced `.Msg[(params)] -> { ... }` (or single-line expression) arm inside `on { ... }`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct HandlerSkeleton {
    pub message: String,
    pub params_text: String,
    pub arm_span: LocalSpan,
    pub body: BodySlice,
    pub has_braces: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StoreSkeleton {
    pub name: String,
    pub is_pub: bool,
    pub head_span: LocalSpan,
    pub header_hash: ContentHash,
    pub full_span: LocalSpan,
    pub model: Option<BodySlice>,
    pub msg: Option<BodySlice>,
    pub on_block: Option<LocalSpan>,
    pub handlers: Vec<HandlerSkeleton>,
    pub helpers: Vec<FnSkeleton>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ComponentKind {
    Widget,
    Node,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ComponentSkeleton {
    pub kind: ComponentKind,
    pub name: String,
    pub is_pub: bool,
    pub head_span: LocalSpan,
    pub header_hash: ContentHash,
    pub full_span: LocalSpan,
    pub model: Option<BodySlice>,
    pub msg: Option<BodySlice>,
    pub view: Option<BodySlice>,
    pub named_views: Vec<(String, BodySlice)>,
    pub on_block: Option<LocalSpan>,
    pub handlers: Vec<HandlerSkeleton>,
    pub helpers: Vec<FnSkeleton>,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum TopItemSkeleton {
    Fn(FnSkeleton),
    Type(TypeSkeleton),
    Enum(EnumSkeleton),
    Spec(SpecSkeleton),
    Ext(ExtSkeleton),
    Global(GlobalSkeleton),
    Style(StyleSkeleton),
    Store(StoreSkeleton),
    Component(ComponentSkeleton),
}

/// Tier A skeleton representation of one source module.
#[derive(Clone, Debug)]
pub struct ModuleItemTree {
    pub module_id: String,
    pub source_hash: ContentHash,
    pub uses: Vec<UseSkeleton>,
    pub items: Vec<TopItemSkeleton>,
    pub diagnostics: Vec<Diagnostic>,
}

impl ModuleItemTree {
    /// Logical body key → content hash map for all sliced function/handler/view/model bodies.
    pub fn body_hashes(&self) -> BTreeMap<String, ContentHash> {
        let mut out = BTreeMap::new();
        for item in &self.items {
            match item {
                TopItemSkeleton::Fn(f) => {
                    if let Some(b) = f.body {
                        out.insert(format!("fn:{}", f.name), b.hash);
                    }
                }
                TopItemSkeleton::Type(t) => {
                    if let Some(b) = t.body {
                        out.insert(format!("type:{}", t.name), b.hash);
                    }
                    for m in &t.methods {
                        if let Some(b) = m.body {
                            out.insert(format!("type:{}.fn:{}", t.name, m.name), b.hash);
                        }
                    }
                }
                TopItemSkeleton::Ext(e) => {
                    for m in &e.methods {
                        if let Some(b) = m.body {
                            out.insert(format!("ext:{}.fn:{}", e.target, m.name), b.hash);
                        }
                    }
                }
                TopItemSkeleton::Store(s) => {
                    if let Some(m) = s.model {
                        out.insert(format!("store:{}.model", s.name), m.hash);
                    }
                    if let Some(msg) = s.msg {
                        out.insert(format!("store:{}.msg", s.name), msg.hash);
                    }
                    for h in &s.handlers {
                        out.insert(format!("store:{}.on.{}", s.name, h.message), h.body.hash);
                    }
                    for helper in &s.helpers {
                        if let Some(b) = helper.body {
                            out.insert(format!("store:{}.fn:{}", s.name, helper.name), b.hash);
                        }
                    }
                }
                TopItemSkeleton::Component(c) => {
                    if let Some(m) = c.model {
                        out.insert(format!("component:{}.model", c.name), m.hash);
                    }
                    if let Some(msg) = c.msg {
                        out.insert(format!("component:{}.msg", c.name), msg.hash);
                    }
                    if let Some(v) = c.view {
                        out.insert(format!("component:{}.view", c.name), v.hash);
                    }
                    for (vname, vbody) in &c.named_views {
                        out.insert(format!("component:{}.view.{vname}", c.name), vbody.hash);
                    }
                    for h in &c.handlers {
                        out.insert(
                            format!("component:{}.on.{}", c.name, h.message),
                            h.body.hash,
                        );
                    }
                    for helper in &c.helpers {
                        if let Some(b) = helper.body {
                            out.insert(format!("component:{}.fn:{}", c.name, helper.name), b.hash);
                        }
                    }
                }
                TopItemSkeleton::Enum(_)
                | TopItemSkeleton::Spec(_)
                | TopItemSkeleton::Global(_)
                | TopItemSkeleton::Style(_) => {}
            }
        }
        out
    }

    pub fn store(&self, name: &str) -> Option<&StoreSkeleton> {
        self.items.iter().find_map(|item| match item {
            TopItemSkeleton::Store(s) if s.name == name => Some(s),
            _ => None,
        })
    }

    pub fn component(&self, name: &str) -> Option<&ComponentSkeleton> {
        self.items.iter().find_map(|item| match item {
            TopItemSkeleton::Component(c) if c.name == name => Some(c),
            _ => None,
        })
    }
}

struct Scanner<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
    end: usize,
}

impl<'a> Scanner<'a> {
    fn new(src: &'a str) -> Self {
        Self {
            src,
            bytes: src.as_bytes(),
            pos: 0,
            end: src.len(),
        }
    }

    fn slice_scanner(src: &'a str, start: usize, end: usize) -> Self {
        Self {
            src,
            bytes: src.as_bytes(),
            pos: start,
            end: end.min(src.len()),
        }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.end
    }

    fn peek(&self) -> Option<u8> {
        (self.pos < self.end).then(|| self.bytes[self.pos])
    }

    fn peek_at(&self, delta: usize) -> Option<u8> {
        let idx = self.pos.checked_add(delta)?;
        (idx < self.end).then(|| self.bytes[idx])
    }

    fn skip_horizontal_ws(&mut self) {
        while self.pos < self.end && matches!(self.bytes[self.pos], b' ' | b'\t' | b'\r') {
            self.pos += 1;
        }
    }

    fn skip_line_comment(&mut self) {
        while self.pos < self.end && self.bytes[self.pos] != b'\n' {
            self.pos += 1;
        }
    }

    fn skip_block_comment(&mut self, open_pos: usize) -> Result<(), Diagnostic> {
        // Starts right on "/*"
        self.pos += 2;
        while self.pos < self.end {
            if self.bytes[self.pos] == b'*' && self.peek_at(1) == Some(b'/') {
                self.pos += 2;
                return Ok(());
            }
            self.pos += 1;
        }
        Err(Diagnostic::new(
            Stage::Text,
            "source.skeleton.unclosed-comment",
            "unclosed `/*` block comment while scanning module skeleton",
            Span {
                start: open_pos,
                end: (open_pos + 2).min(self.end),
            },
        ))
    }

    fn skip_ws_and_comments(&mut self) -> Result<(), Diagnostic> {
        loop {
            while self.pos < self.end
                && matches!(self.bytes[self.pos], b' ' | b'\t' | b'\r' | b'\n')
            {
                self.pos += 1;
            }
            if self.pos >= self.end {
                return Ok(());
            }
            if self.bytes[self.pos] == b'/' && self.peek_at(1) == Some(b'/') {
                self.skip_line_comment();
                continue;
            }
            if self.bytes[self.pos] == b'/' && self.peek_at(1) == Some(b'*') {
                let open = self.pos;
                self.skip_block_comment(open)?;
                continue;
            }
            return Ok(());
        }
    }

    fn skip_string(&mut self) {
        // Consumes `"..."` starting at opening `"`.
        if self.peek() != Some(b'"') {
            return;
        }
        self.pos += 1;
        while self.pos < self.end {
            let b = self.bytes[self.pos];
            self.pos += 1;
            if b == b'\\' {
                if self.pos < self.end {
                    self.pos += 1;
                }
            } else if b == b'"' {
                return;
            }
        }
    }

    fn skip_char_literal(&mut self) {
        // Consume `'...'` when it looks like a char literal on the current line.
        if self.peek() != Some(b'\'') {
            return;
        }
        let start = self.pos;
        let mut p = start + 1;
        let max_look = (start + 12).min(self.end);
        while p < max_look {
            let b = self.bytes[p];
            if b == b'\n' || b == b'\r' {
                self.pos = start + 1;
                return;
            }
            p += 1;
            if b == b'\\' {
                if p < max_look {
                    p += 1;
                }
            } else if b == b'\'' {
                self.pos = p;
                return;
            }
        }
        self.pos = start + 1;
    }

    fn skip_fstring(&mut self) -> Result<(), Diagnostic> {
        // Starts at `f"`.
        if !(self.peek() == Some(b'f') && self.peek_at(1) == Some(b'"')) {
            return Ok(());
        }
        self.pos += 2;
        while self.pos < self.end {
            let b = self.bytes[self.pos];
            if b == b'\\' {
                self.pos = (self.pos + 2).min(self.end);
                continue;
            }
            if b == b'$' && self.peek_at(1) == Some(b'{') {
                let brace = self.pos + 1;
                self.pos = brace;
                let _ = self.skip_balanced_braces(brace)?;
                continue;
            }
            self.pos += 1;
            if b == b'"' {
                return Ok(());
            }
        }
        Ok(())
    }

    /// Consume `{ ... }` starting at `open_pos`, returning the byte offset right after `}`.
    fn skip_balanced_braces(&mut self, open_pos: usize) -> Result<usize, Diagnostic> {
        if self.pos != open_pos || self.peek() != Some(b'{') {
            return Err(Diagnostic::new(
                Stage::Text,
                "source.skeleton.expected-brace",
                "expected `{` while skipping block",
                Span {
                    start: self.pos,
                    end: (self.pos + 1).min(self.end),
                },
            ));
        }
        self.pos += 1;
        let mut depth = 1usize;
        while self.pos < self.end {
            let b = self.bytes[self.pos];
            match b {
                b'/' if self.peek_at(1) == Some(b'/') => self.skip_line_comment(),
                b'/' if self.peek_at(1) == Some(b'*') => {
                    let cpos = self.pos;
                    self.skip_block_comment(cpos)?;
                }
                b'f' if self.peek_at(1) == Some(b'"') => self.skip_fstring()?,
                b'"' => self.skip_string(),
                b'\'' => self.skip_char_literal(),
                b'{' => {
                    depth += 1;
                    self.pos += 1;
                }
                b'}' => {
                    depth -= 1;
                    self.pos += 1;
                    if depth == 0 {
                        return Ok(self.pos);
                    }
                }
                _ => self.pos += 1,
            }
        }
        Err(Diagnostic::new(
            Stage::Text,
            "source.skeleton.unclosed-brace",
            "unclosed `{` block while scanning module skeleton",
            Span {
                start: open_pos,
                end: (open_pos + 1).min(self.end),
            },
        ))
    }

    fn skip_balanced_delim(&mut self, open: u8, close: u8) -> Result<(), Diagnostic> {
        if self.peek() != Some(open) {
            return Ok(());
        }
        let open_pos = self.pos;
        self.pos += 1;
        let mut depth = 1usize;
        while self.pos < self.end {
            let b = self.bytes[self.pos];
            match b {
                b'/' if self.peek_at(1) == Some(b'/') => self.skip_line_comment(),
                b'/' if self.peek_at(1) == Some(b'*') => {
                    let cpos = self.pos;
                    self.skip_block_comment(cpos)?;
                }
                b'f' if self.peek_at(1) == Some(b'"') => self.skip_fstring()?,
                b'"' => self.skip_string(),
                b'\'' => self.skip_char_literal(),
                b if b == open => {
                    depth += 1;
                    self.pos += 1;
                }
                b if b == close => {
                    depth -= 1;
                    self.pos += 1;
                    if depth == 0 {
                        return Ok(());
                    }
                }
                _ => self.pos += 1,
            }
        }
        Err(Diagnostic::new(
            Stage::Text,
            "source.skeleton.unclosed-delim",
            format!(
                "unclosed `{}` while scanning module skeleton",
                open as char
            ),
            Span {
                start: open_pos,
                end: (open_pos + 1).min(self.end),
            },
        ))
    }

    fn read_ident(&mut self) -> Option<(&'a str, LocalSpan)> {
        if self.pos >= self.end {
            return None;
        }
        let first = self.bytes[self.pos];
        if !(first.is_ascii_alphabetic() || first == b'_') {
            return None;
        }
        let start = self.pos;
        self.pos += 1;
        while self.pos < self.end {
            let b = self.bytes[self.pos];
            if b.is_ascii_alphanumeric() || b == b'_' {
                self.pos += 1;
            } else {
                break;
            }
        }
        Some((
            &self.src[start..self.pos],
            LocalSpan {
                start,
                end: self.pos,
            },
        ))
    }

    fn peek_word(&self) -> Option<&'a str> {
        if self.pos >= self.end {
            return None;
        }
        let first = self.bytes[self.pos];
        if !(first.is_ascii_alphabetic() || first == b'_') {
            return None;
        }
        let mut p = self.pos + 1;
        while p < self.end {
            let b = self.bytes[p];
            if b.is_ascii_alphanumeric() || b == b'_' {
                p += 1;
            } else {
                break;
            }
        }
        Some(&self.src[self.pos..p])
    }

    fn consume_word(&mut self, expected: &str) -> bool {
        if self.peek_word() == Some(expected) {
            self.pos += expected.len();
            true
        } else {
            false
        }
    }

    /// Skip header tokens up to `{` (returns `Some(brace_pos)`) or end-of-declaration newline/`;`
    /// while respecting balanced `(...)`, `[...]`, strings, and comments.
    fn scan_header_to_brace_or_line_end(&mut self) -> Result<Option<usize>, Diagnostic> {
        let mut paren_depth = 0usize;
        let mut bracket_depth = 0usize;
        let mut angle_depth = 0usize;
        while self.pos < self.end {
            let b = self.bytes[self.pos];
            match b {
                b'/' if self.peek_at(1) == Some(b'/') => self.skip_line_comment(),
                b'/' if self.peek_at(1) == Some(b'*') => {
                    let c = self.pos;
                    self.skip_block_comment(c)?;
                }
                b'f' if self.peek_at(1) == Some(b'"') => self.skip_fstring()?,
                b'"' => self.skip_string(),
                b'\'' => self.skip_char_literal(),
                b'(' => {
                    paren_depth += 1;
                    self.pos += 1;
                }
                b')' => {
                    paren_depth = paren_depth.saturating_sub(1);
                    self.pos += 1;
                }
                b'[' => {
                    bracket_depth += 1;
                    self.pos += 1;
                }
                b']' => {
                    bracket_depth = bracket_depth.saturating_sub(1);
                    self.pos += 1;
                }
                b'<' if paren_depth == 0 && bracket_depth == 0 => {
                    angle_depth += 1;
                    self.pos += 1;
                }
                b'>' if angle_depth > 0 && paren_depth == 0 && bracket_depth == 0 => {
                    angle_depth -= 1;
                    self.pos += 1;
                }
                b'{' if paren_depth == 0 && bracket_depth == 0 => {
                    return Ok(Some(self.pos));
                }
                b';' if paren_depth == 0 && bracket_depth == 0 => {
                    self.pos += 1;
                    return Ok(None);
                }
                b'\n' if paren_depth == 0 && bracket_depth == 0 && angle_depth == 0 => {
                    // Check if next non-ws token on next line begins with `{` or continuation?
                    // For fn/type/spec/store/widget headers, if `{` isn't on the signature line,
                    // check after whitespace if `{` follows immediately.
                    let saved = self.pos;
                    self.skip_ws_and_comments()?;
                    if self.peek() == Some(b'{') {
                        return Ok(Some(self.pos));
                    }
                    self.pos = saved + 1;
                    return Ok(None);
                }
                _ => self.pos += 1,
            }
        }
        Ok(None)
    }

    fn skip_stmt_or_block(&mut self) -> Result<usize, Diagnostic> {
        let mut paren_depth = 0usize;
        let mut bracket_depth = 0usize;
        while self.pos < self.end {
            let b = self.bytes[self.pos];
            match b {
                b'/' if self.peek_at(1) == Some(b'/') => self.skip_line_comment(),
                b'/' if self.peek_at(1) == Some(b'*') => {
                    let c = self.pos;
                    self.skip_block_comment(c)?;
                }
                b'f' if self.peek_at(1) == Some(b'"') => self.skip_fstring()?,
                b'"' => self.skip_string(),
                b'\'' => self.skip_char_literal(),
                b'(' => {
                    paren_depth += 1;
                    self.pos += 1;
                }
                b')' => {
                    paren_depth = paren_depth.saturating_sub(1);
                    self.pos += 1;
                }
                b'[' => {
                    bracket_depth += 1;
                    self.pos += 1;
                }
                b']' => {
                    bracket_depth = bracket_depth.saturating_sub(1);
                    self.pos += 1;
                }
                b'{' => {
                    let open = self.pos;
                    let after = self.skip_balanced_braces(open)?;
                    if paren_depth == 0 && bracket_depth == 0 {
                        // Continue scanning if there's more on the same line (e.g. `{ ... } + 1`),
                        // otherwise finish at line boundary.
                        self.skip_horizontal_ws();
                        if self.is_eof() || matches!(self.peek(), Some(b'\n' | b'\r' | b';')) {
                            return Ok(after);
                        }
                    }
                }
                b';' if paren_depth == 0 && bracket_depth == 0 => {
                    let end = self.pos;
                    self.pos += 1;
                    return Ok(end);
                }
                b'\n' if paren_depth == 0 && bracket_depth == 0 => {
                    let end = self.pos;
                    self.pos += 1;
                    return Ok(end);
                }
                _ => self.pos += 1,
            }
        }
        Ok(self.end)
    }

    /// Consume single-line statement without braces (for single-line `use` or `.Msg -> expr`).
    fn skip_single_line_expr(&mut self) -> Result<usize, Diagnostic> {
        let mut paren_depth = 0usize;
        let mut bracket_depth = 0usize;
        while self.pos < self.end {
            let b = self.bytes[self.pos];
            match b {
                b'/' if self.peek_at(1) == Some(b'/') => {
                    let end = self.pos;
                    self.skip_line_comment();
                    return Ok(end);
                }
                b'/' if self.peek_at(1) == Some(b'*') => {
                    let c = self.pos;
                    self.skip_block_comment(c)?;
                }
                b'f' if self.peek_at(1) == Some(b'"') => self.skip_fstring()?,
                b'"' => self.skip_string(),
                b'\'' => self.skip_char_literal(),
                b'(' => {
                    paren_depth += 1;
                    self.pos += 1;
                }
                b')' => {
                    paren_depth = paren_depth.saturating_sub(1);
                    self.pos += 1;
                }
                b'[' => {
                    bracket_depth += 1;
                    self.pos += 1;
                }
                b']' => {
                    bracket_depth = bracket_depth.saturating_sub(1);
                    self.pos += 1;
                }
                b'{' => {
                    let open = self.pos;
                    let _ = self.skip_balanced_braces(open)?;
                }
                b';' | b'\n' if paren_depth == 0 && bracket_depth == 0 => {
                    let end = self.pos;
                    self.pos += 1;
                    return Ok(end);
                }
                b'}' if paren_depth == 0 && bracket_depth == 0 => {
                    // Closed outer `on { ... }` brace cleanly without consuming `}`.
                    return Ok(self.pos);
                }
                _ => self.pos += 1,
            }
        }
        Ok(self.end)
    }
}

fn normalized_hash(text: &str) -> ContentHash {
    sha256(text.trim().as_bytes())
}

fn make_body_slice(source: &str, open_brace: usize, close_after: usize) -> BodySlice {
    let span = LocalSpan {
        start: open_brace,
        end: close_after,
    };
    BodySlice {
        span,
        hash: sha256(span.slice(source).as_bytes()),
    }
}

fn parse_use_stmt(
    sc: &mut Scanner<'_>,
    start_pos: usize,
    is_pub: bool,
) -> Result<Option<UseSkeleton>, Diagnostic> {
    sc.skip_ws_and_comments()?;
    if sc.peek() == Some(b'{') {
        // Widget-scoped `use { package: official from "./components" }` or block `use { ... }`.
        let open = sc.pos;
        let _ = sc.skip_balanced_braces(open)?;
        return Ok(None);
    }
    let line_start = sc.pos;
    let line_end = sc.skip_single_line_expr()?;
    let raw = sc.src[line_start..line_end].trim();
    if raw.is_empty() {
        return Ok(None);
    }

    // Parse `path.to.mod[: sym1, sym2] [as alias]`
    let (path_part, rest_symbols) = match raw.split_once(':') {
        Some((left, right)) => (left.trim(), Some(right.trim())),
        None => (raw, None),
    };

    let (path_str, alias) = if let Some((p, a)) = path_part.split_once(" as ") {
        (p.trim(), Some(a.trim().to_string()))
    } else if let Some(rest) = rest_symbols {
        let mut syms = Vec::new();
        for seg in rest.split(',') {
            let s = seg.trim();
            if !s.is_empty() {
                syms.push(s.to_string());
            }
        }
        let module_path: Vec<String> = path_part
            .split('.')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();
        return Ok(Some(UseSkeleton {
            is_pub,
            module_path,
            symbols: syms,
            alias: None,
            span: LocalSpan {
                start: start_pos,
                end: line_end,
            },
        }));
    } else {
        (path_part, None)
    };

    let mut symbols = Vec::new();
    let alias_clean = if let Some((s_part, a_part)) = rest_symbols
        .unwrap_or("")
        .split_once(" as ")
    {
        for seg in s_part.split(',') {
            let s = seg.trim();
            if !s.is_empty() {
                symbols.push(s.to_string());
            }
        }
        Some(a_part.trim().to_string())
    } else {
        alias
    };

    let module_path: Vec<String> = path_str
        .split('.')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();
    if module_path.is_empty() {
        return Ok(None);
    }
    Ok(Some(UseSkeleton {
        is_pub,
        module_path,
        symbols,
        alias: alias_clean,
        span: LocalSpan {
            start: start_pos,
            end: line_end,
        },
    }))
}

fn scan_fn_skeleton(
    sc: &mut Scanner<'_>,
    start_pos: usize,
    is_pub: bool,
    is_static: bool,
) -> Result<Option<FnSkeleton>, Diagnostic> {
    sc.skip_ws_and_comments()?;
    let Some((name, _)) = sc.read_ident() else {
        let _ = sc.skip_stmt_or_block()?;
        return Ok(None);
    };
    let brace_opt = sc.scan_header_to_brace_or_line_end()?;
    let header_end = brace_opt.unwrap_or(sc.pos);
    let header_span = LocalSpan {
        start: start_pos,
        end: header_end,
    };
    let header_hash = normalized_hash(header_span.slice(sc.src));
    let (body, full_end) = if let Some(open_pos) = brace_opt {
        let after = sc.skip_balanced_braces(open_pos)?;
        (Some(make_body_slice(sc.src, open_pos, after)), after)
    } else {
        (None, sc.pos)
    };
    Ok(Some(FnSkeleton {
        name: name.to_string(),
        is_pub,
        is_static,
        header_span,
        header_hash,
        body,
        full_span: LocalSpan {
            start: start_pos,
            end: full_end,
        },
    }))
}

fn scan_methods_inside_block(
    src: &str,
    open_brace: usize,
    close_after: usize,
) -> Result<Vec<FnSkeleton>, Diagnostic> {
    let inner_end = close_after.saturating_sub(1);
    let mut inner = Scanner::slice_scanner(src, open_brace + 1, inner_end);
    let mut methods = Vec::new();
    while !inner.is_eof() {
        inner.skip_ws_and_comments()?;
        if inner.is_eof() {
            break;
        }
        let item_start = inner.pos;
        if inner.peek() == Some(b'#') || inner.peek() == Some(b'@') {
            if inner.peek() == Some(b'#') && inner.peek_at(1) == Some(b'[') {
                inner.pos += 1;
                inner.skip_balanced_delim(b'[', b']')?;
                continue;
            }
            let _ = inner.skip_single_line_expr()?;
            continue;
        }
        let is_pub = inner.consume_word("pub");
        if is_pub {
            inner.skip_ws_and_comments()?;
        }
        let is_static = inner.consume_word("static");
        if is_static {
            inner.skip_ws_and_comments()?;
        }
        if inner.consume_word("fn") {
            if let Some(m) = scan_fn_skeleton(&mut inner, item_start, is_pub, is_static)? {
                methods.push(m);
            }
        } else {
            let _ = inner.skip_stmt_or_block()?;
        }
    }
    Ok(methods)
}

fn scan_on_block_handlers(
    src: &str,
    open_brace: usize,
    close_after: usize,
) -> Result<Vec<HandlerSkeleton>, Diagnostic> {
    let inner_end = close_after.saturating_sub(1);
    let mut inner = Scanner::slice_scanner(src, open_brace + 1, inner_end);
    let mut handlers = Vec::new();
    while !inner.is_eof() {
        inner.skip_ws_and_comments()?;
        if inner.is_eof() {
            break;
        }
        let arm_start = inner.pos;
        if inner.peek() != Some(b'.') {
            let _ = inner.skip_stmt_or_block()?;
            continue;
        }
        inner.pos += 1; // skip `.`
        let Some((msg_name, _)) = inner.read_ident() else {
            let _ = inner.skip_stmt_or_block()?;
            continue;
        };
        inner.skip_ws_and_comments()?;
        let params_text = if inner.peek() == Some(b'(') {
            let p_start = inner.pos;
            inner.skip_balanced_delim(b'(', b')')?;
            src[p_start..inner.pos].trim().to_string()
        } else {
            String::new()
        };
        inner.skip_ws_and_comments()?;
        if inner.peek() == Some(b'-') && inner.peek_at(1) == Some(b'>') {
            inner.pos += 2;
        } else {
            let _ = inner.skip_stmt_or_block()?;
            continue;
        }
        inner.skip_ws_and_comments()?;
        if inner.peek() == Some(b'{') {
            let b_open = inner.pos;
            let b_after = inner.skip_balanced_braces(b_open)?;
            let body = make_body_slice(src, b_open, b_after);
            handlers.push(HandlerSkeleton {
                message: msg_name.to_string(),
                params_text,
                arm_span: LocalSpan {
                    start: arm_start,
                    end: b_after,
                },
                body,
                has_braces: true,
            });
        } else {
            let e_start = inner.pos;
            let e_end = inner.skip_single_line_expr()?;
            let trimmed_end = src[e_start..e_end].trim_end().len() + e_start;
            let span = LocalSpan {
                start: e_start,
                end: trimmed_end.max(e_start),
            };
            handlers.push(HandlerSkeleton {
                message: msg_name.to_string(),
                params_text,
                arm_span: LocalSpan {
                    start: arm_start,
                    end: trimmed_end.max(e_start),
                },
                body: BodySlice {
                    span,
                    hash: sha256(span.slice(src).as_bytes()),
                },
                has_braces: false,
            });
        }
    }
    Ok(handlers)
}

#[allow(clippy::type_complexity)]
fn scan_component_or_store_members(
    src: &str,
    open_brace: usize,
    close_after: usize,
) -> Result<
    (
        Option<BodySlice>,
        Option<BodySlice>,
        Option<BodySlice>,
        Vec<(String, BodySlice)>,
        Option<LocalSpan>,
        Vec<HandlerSkeleton>,
        Vec<FnSkeleton>,
    ),
    Diagnostic,
> {
    let inner_end = close_after.saturating_sub(1);
    let mut inner = Scanner::slice_scanner(src, open_brace + 1, inner_end);
    let mut model = None;
    let mut msg = None;
    let mut view = None;
    let mut named_views = Vec::new();
    let mut on_block = None;
    let mut handlers = Vec::new();
    let mut helpers = Vec::new();

    while !inner.is_eof() {
        inner.skip_ws_and_comments()?;
        if inner.is_eof() {
            break;
        }
        let item_start = inner.pos;
        if inner.peek() == Some(b'#') && inner.peek_at(1) == Some(b'[') {
            inner.pos += 1;
            inner.skip_balanced_delim(b'[', b']')?;
            continue;
        }
        let is_pub = inner.consume_word("pub");
        if is_pub {
            inner.skip_ws_and_comments()?;
        }
        let is_static = inner.consume_word("static");
        if is_static {
            inner.skip_ws_and_comments()?;
        }

        match inner.peek_word() {
            Some("use") => {
                inner.pos += "use".len();
                let _ = parse_use_stmt(&mut inner, item_start, is_pub)?;
            }
            Some("fn") => {
                inner.pos += "fn".len();
                if let Some(f) = scan_fn_skeleton(&mut inner, item_start, is_pub, is_static)? {
                    helpers.push(f);
                }
            }
            Some("model") => {
                inner.pos += "model".len();
                if let Some(b_open) = inner.scan_header_to_brace_or_line_end()? {
                    let b_after = inner.skip_balanced_braces(b_open)?;
                    model = Some(make_body_slice(src, b_open, b_after));
                }
            }
            Some("msg") => {
                inner.pos += "msg".len();
                if let Some(b_open) = inner.scan_header_to_brace_or_line_end()? {
                    let b_after = inner.skip_balanced_braces(b_open)?;
                    msg = Some(make_body_slice(src, b_open, b_after));
                }
            }
            Some("view") => {
                inner.pos += "view".len();
                inner.skip_ws_and_comments()?;
                let view_name = inner.read_ident().map(|(n, _)| n.to_string());
                if let Some(b_open) = inner.scan_header_to_brace_or_line_end()? {
                    let b_after = inner.skip_balanced_braces(b_open)?;
                    let slice = make_body_slice(src, b_open, b_after);
                    if let Some(name) = view_name {
                        named_views.push((name, slice));
                    } else {
                        view = Some(slice);
                    }
                }
            }
            Some("on") => {
                inner.pos += "on".len();
                if let Some(b_open) = inner.scan_header_to_brace_or_line_end()? {
                    let b_after = inner.skip_balanced_braces(b_open)?;
                    on_block = Some(LocalSpan {
                        start: b_open,
                        end: b_after,
                    });
                    let mut on_handlers = scan_on_block_handlers(src, b_open, b_after)?;
                    handlers.append(&mut on_handlers);
                }
            }
            _ => {
                let _ = inner.skip_stmt_or_block()?;
            }
        }
    }

    Ok((model, msg, view, named_views, on_block, handlers, helpers))
}

/// Scan one source file into a Tier A [`ModuleItemTree`] without parsing function or handler bodies.
pub fn scan_module_item_tree(module_id: &str, source: &str) -> Result<ModuleItemTree, Diagnostic> {
    let mut sc = Scanner::new(source);
    let mut uses = Vec::new();
    let mut items = Vec::new();
    let mut diagnostics = Vec::new();
    let mut declared_names: BTreeMap<String, LocalSpan> = BTreeMap::new();

    let mut record_decl = |name: &str, span: LocalSpan| {
        if let Some(prev) = declared_names.get(name) {
            diagnostics.push(Diagnostic::new(
                Stage::Text,
                "source.redefinition",
                format!(
                    "duplicate top-level declaration `{name}` in module `{module_id}` (previously declared at {}..{})",
                    prev.start, prev.end
                ),
                span.into(),
            ));
        } else {
            declared_names.insert(name.to_string(), span);
        }
    };

    while !sc.is_eof() {
        sc.skip_ws_and_comments()?;
        if sc.is_eof() {
            break;
        }
        let start_pos = sc.pos;
        if sc.peek() == Some(b'#') && sc.peek_at(1) == Some(b'[') {
            sc.pos += 1;
            sc.skip_balanced_delim(b'[', b']')?;
            continue;
        }
        if sc.peek() == Some(b'@') {
            let _ = sc.skip_single_line_expr()?;
            continue;
        }

        let is_pub = sc.consume_word("pub");
        if is_pub {
            sc.skip_ws_and_comments()?;
        }
        let is_static = sc.consume_word("static");
        if is_static {
            sc.skip_ws_and_comments()?;
        }

        match sc.peek_word() {
            Some("use") => {
                sc.pos += "use".len();
                if let Some(u) = parse_use_stmt(&mut sc, start_pos, is_pub)? {
                    uses.push(u);
                }
            }
            Some("fn") => {
                sc.pos += "fn".len();
                if let Some(f) = scan_fn_skeleton(&mut sc, start_pos, is_pub, is_static)? {
                    record_decl(&f.name, f.header_span);
                    items.push(TopItemSkeleton::Fn(f));
                }
            }
            Some("type") => {
                sc.pos += "type".len();
                sc.skip_ws_and_comments()?;
                let Some((name, name_span)) = sc.read_ident() else {
                    let _ = sc.skip_stmt_or_block()?;
                    continue;
                };
                let brace_opt = sc.scan_header_to_brace_or_line_end()?;
                let head_end = brace_opt.unwrap_or(sc.pos);
                let head_span = LocalSpan {
                    start: start_pos,
                    end: head_end,
                };
                let header_hash = normalized_hash(head_span.slice(source));
                let (body, methods, full_end) = if let Some(b_open) = brace_opt {
                    let b_after = sc.skip_balanced_braces(b_open)?;
                    let methods = scan_methods_inside_block(source, b_open, b_after)?;
                    (
                        Some(make_body_slice(source, b_open, b_after)),
                        methods,
                        b_after,
                    )
                } else {
                    (None, Vec::new(), sc.pos)
                };
                record_decl(name, name_span);
                items.push(TopItemSkeleton::Type(TypeSkeleton {
                    name: name.to_string(),
                    is_pub,
                    head_span,
                    header_hash,
                    body,
                    methods,
                    full_span: LocalSpan {
                        start: start_pos,
                        end: full_end,
                    },
                }));
            }
            Some("enum") => {
                sc.pos += "enum".len();
                sc.skip_ws_and_comments()?;
                let Some((name, name_span)) = sc.read_ident() else {
                    let _ = sc.skip_stmt_or_block()?;
                    continue;
                };
                let brace_opt = sc.scan_header_to_brace_or_line_end()?;
                let head_end = brace_opt.unwrap_or(sc.pos);
                let head_span = LocalSpan {
                    start: start_pos,
                    end: head_end,
                };
                let header_hash = normalized_hash(head_span.slice(source));
                let (body, full_end) = if let Some(b_open) = brace_opt {
                    let b_after = sc.skip_balanced_braces(b_open)?;
                    (Some(make_body_slice(source, b_open, b_after)), b_after)
                } else {
                    (None, sc.pos)
                };
                record_decl(name, name_span);
                items.push(TopItemSkeleton::Enum(EnumSkeleton {
                    name: name.to_string(),
                    is_pub,
                    head_span,
                    header_hash,
                    body,
                    full_span: LocalSpan {
                        start: start_pos,
                        end: full_end,
                    },
                }));
            }
            Some("spec") => {
                sc.pos += "spec".len();
                sc.skip_ws_and_comments()?;
                let Some((name, name_span)) = sc.read_ident() else {
                    let _ = sc.skip_stmt_or_block()?;
                    continue;
                };
                let brace_opt = sc.scan_header_to_brace_or_line_end()?;
                let head_end = brace_opt.unwrap_or(sc.pos);
                let head_span = LocalSpan {
                    start: start_pos,
                    end: head_end,
                };
                let header_hash = normalized_hash(head_span.slice(source));
                let (body, full_end) = if let Some(b_open) = brace_opt {
                    let b_after = sc.skip_balanced_braces(b_open)?;
                    (Some(make_body_slice(source, b_open, b_after)), b_after)
                } else {
                    (None, sc.pos)
                };
                record_decl(name, name_span);
                items.push(TopItemSkeleton::Spec(SpecSkeleton {
                    name: name.to_string(),
                    is_pub,
                    head_span,
                    header_hash,
                    body,
                    full_span: LocalSpan {
                        start: start_pos,
                        end: full_end,
                    },
                }));
            }
            Some("ext") => {
                sc.pos += "ext".len();
                sc.skip_ws_and_comments()?;
                let Some((target, _)) = sc.read_ident() else {
                    let _ = sc.skip_stmt_or_block()?;
                    continue;
                };
                let after_target = sc.pos;
                let brace_opt = sc.scan_header_to_brace_or_line_end()?;
                let Some(b_open) = brace_opt else {
                    continue;
                };
                let middle = source[after_target..b_open].trim();
                let spec = middle
                    .strip_prefix("for ")
                    .or_else(|| middle.strip_prefix("spec "))
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty());
                let head_span = LocalSpan {
                    start: start_pos,
                    end: b_open,
                };
                let header_hash = normalized_hash(head_span.slice(source));
                let b_after = sc.skip_balanced_braces(b_open)?;
                let methods = scan_methods_inside_block(source, b_open, b_after)?;
                let body = make_body_slice(source, b_open, b_after);
                items.push(TopItemSkeleton::Ext(ExtSkeleton {
                    target: target.to_string(),
                    spec,
                    head_span,
                    header_hash,
                    body,
                    methods,
                    full_span: LocalSpan {
                        start: start_pos,
                        end: b_after,
                    },
                }));
            }
            Some(kw @ ("const" | "var" | "let")) => {
                let mutable = kw != "const";
                sc.pos += kw.len();
                sc.skip_ws_and_comments()?;
                let Some((name, name_span)) = sc.read_ident() else {
                    let _ = sc.skip_stmt_or_block()?;
                    continue;
                };
                let end_pos = sc.skip_stmt_or_block()?;
                let span = LocalSpan {
                    start: start_pos,
                    end: end_pos,
                };
                record_decl(name, name_span);
                items.push(TopItemSkeleton::Global(GlobalSkeleton {
                    name: name.to_string(),
                    mutable,
                    is_pub,
                    span,
                    content_hash: normalized_hash(span.slice(source)),
                }));
            }
            Some("style") => {
                sc.pos += "style".len();
                sc.skip_ws_and_comments()?;
                let Some((name, name_span)) = sc.read_ident() else {
                    let _ = sc.skip_stmt_or_block()?;
                    continue;
                };
                let end_pos = sc.skip_stmt_or_block()?;
                let span = LocalSpan {
                    start: start_pos,
                    end: end_pos,
                };
                let def = parse_style_def_decl(span.slice(source))
                    .map(|(_, d)| d)
                    .unwrap_or(StyleDefKind::Opaque);
                record_decl(name, name_span);
                items.push(TopItemSkeleton::Style(StyleSkeleton {
                    name: name.to_string(),
                    is_pub,
                    span,
                    content_hash: normalized_hash(span.slice(source)),
                    def,
                }));
            }
            Some("store") => {
                sc.pos += "store".len();
                sc.skip_ws_and_comments()?;
                let Some((name, name_span)) = sc.read_ident() else {
                    let _ = sc.skip_stmt_or_block()?;
                    continue;
                };
                let Some(b_open) = sc.scan_header_to_brace_or_line_end()? else {
                    continue;
                };
                let b_after = sc.skip_balanced_braces(b_open)?;
                let head_span = LocalSpan {
                    start: start_pos,
                    end: b_open,
                };
                let header_hash = normalized_hash(head_span.slice(source));
                let (model, msg, _view, _named_views, on_block, handlers, helpers) =
                    scan_component_or_store_members(source, b_open, b_after)?;
                record_decl(name, name_span);
                items.push(TopItemSkeleton::Store(StoreSkeleton {
                    name: name.to_string(),
                    is_pub,
                    head_span,
                    header_hash,
                    full_span: LocalSpan {
                        start: start_pos,
                        end: b_after,
                    },
                    model,
                    msg,
                    on_block,
                    handlers,
                    helpers,
                }));
            }
            Some(kw @ ("widget" | "node")) => {
                let kind = if kw == "widget" {
                    ComponentKind::Widget
                } else {
                    ComponentKind::Node
                };
                sc.pos += kw.len();
                sc.skip_ws_and_comments()?;
                let Some((name, name_span)) = sc.read_ident() else {
                    let _ = sc.skip_stmt_or_block()?;
                    continue;
                };
                let Some(b_open) = sc.scan_header_to_brace_or_line_end()? else {
                    continue;
                };
                let b_after = sc.skip_balanced_braces(b_open)?;
                let head_span = LocalSpan {
                    start: start_pos,
                    end: b_open,
                };
                let header_hash = normalized_hash(head_span.slice(source));
                let (model, msg, view, named_views, on_block, handlers, helpers) =
                    scan_component_or_store_members(source, b_open, b_after)?;
                record_decl(name, name_span);
                items.push(TopItemSkeleton::Component(ComponentSkeleton {
                    kind,
                    name: name.to_string(),
                    is_pub,
                    head_span,
                    header_hash,
                    full_span: LocalSpan {
                        start: start_pos,
                        end: b_after,
                    },
                    model,
                    msg,
                    view,
                    named_views,
                    on_block,
                    handlers,
                    helpers,
                }));
            }
            _ => {
                let _ = sc.skip_stmt_or_block()?;
            }
        }
    }

    Ok(ModuleItemTree {
        module_id: module_id.to_string(),
        source_hash: sha256(source.as_bytes()),
        uses,
        items,
        diagnostics,
    })
}

fn has_unannotated_handler_param(params_text: &str) -> bool {
    let trimmed = params_text.trim();
    let inner = trimmed
        .strip_prefix('(')
        .and_then(|s| s.strip_suffix(')'))
        .unwrap_or(trimmed);
    if inner.trim().is_empty() {
        return false;
    }
    inner.split(',').any(|param| {
        let p = param.trim();
        !p.is_empty() && !p.contains(':') && p.split_whitespace().count() == 1
    })
}

fn msg_block_declares_variant(msg_src: &str, name: &str) -> bool {
    for line in msg_src.lines() {
        let code = line.split("//").next().unwrap_or("");
        let bytes = code.as_bytes();
        let len = bytes.len();
        let mut i = 0usize;
        while i < len {
            let b = bytes[i];
            if b.is_ascii_alphabetic() || b == b'_' {
                let start = i;
                i += 1;
                while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                if &code[start..i] == name {
                    return true;
                }
            } else {
                i += 1;
            }
        }
    }
    false
}

/// Replace bodies of brace-delimited `on` handlers NOT in `keep_handlers` with empty
/// newline-preserving `{ ... }` blocks so unexecuted handler bodies undergo ZERO lowering
/// while keeping module line numbers and `model`/`msg`/`view`/`helpers` byte-for-byte intact.
/// Handler bodies that supply an undeclared payload type remain available to the binder.
pub fn stub_untouched_handlers(
    source: &str,
    tree: &ModuleItemTree,
    keep_handlers: &BTreeSet<&str>,
) -> String {
    stub_views_and_untouched_handlers(source, tree, keep_handlers, false)
}

/// Like [`stub_untouched_handlers`], and when `stub_views == true` (for on-demand
/// `SingleHandler` compilation), also replaces component `view` / named `view` blocks
/// with minimal newline-preserving `{ text "" {} }` stubs so CST parsing skips view trees.
pub fn stub_views_and_untouched_handlers(
    source: &str,
    tree: &ModuleItemTree,
    keep_handlers: &BTreeSet<&str>,
    stub_views: bool,
) -> String {
    // (span, newlines, is_view)
    let mut replacements: Vec<(LocalSpan, usize, bool)> = Vec::new();
    for item in &tree.items {
        let (owner, handlers, msg) = match item {
            TopItemSkeleton::Store(s) => (&s.name, &s.handlers, s.msg),
            TopItemSkeleton::Component(c) => {
                if stub_views {
                    for v in c.view.iter().chain(c.named_views.iter().map(|(_, b)| b)) {
                        let newlines = v
                            .span
                            .slice(source)
                            .bytes()
                            .filter(|&b| b == b'\n')
                            .count();
                        replacements.push((v.span, newlines, true));
                    }
                }
                (&c.name, &c.handlers, c.msg)
            }
            _ => continue,
        };
        let msg_src = msg.map(|block| block.span.slice(source));
        for h in handlers {
            if !h.has_braces {
                continue;
            }
            let qual = format!("{owner}.{}", h.message);
            let supplies_payload = has_unannotated_handler_param(&h.params_text)
                && !msg_src.is_some_and(|src| msg_block_declares_variant(src, &h.message));
            if keep_handlers.contains(h.message.as_str())
                || keep_handlers.contains(qual.as_str())
                || supplies_payload
            {
                continue;
            }
            let newlines = h
                .body
                .span
                .slice(source)
                .bytes()
                .filter(|&b| b == b'\n')
                .count();
            replacements.push((h.body.span, newlines, false));
        }
    }
    if replacements.is_empty() {
        return source.to_string();
    }
    replacements.sort_by_key(|(sp, _, _)| sp.start);
    let mut out = String::with_capacity(source.len());
    let mut cursor = 0usize;
    for (sp, newlines, is_view) in replacements {
        if sp.start < cursor || sp.end > source.len() {
            continue;
        }
        out.push_str(&source[cursor..sp.start]);
        if is_view {
            out.push_str("{ text \"\" {}");
        } else {
            out.push('{');
        }
        for _ in 0..newlines {
            out.push('\n');
        }
        out.push('}');
        cursor = sp.end;
    }
    out.push_str(&source[cursor..]);
    out
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ExportKind {
    Fn,
    Type,
    Enum,
    Spec,
    Global,
    Style,
    Store,
    Component,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ExportEntry {
    pub module_id: String,
    pub name: String,
    pub kind: ExportKind,
    pub is_pub: bool,
    pub span: LocalSpan,
    pub signature_hash: ContentHash,
}

/// Recorded absence fact so an incremental edit adding a previously-missing symbol
/// or `ext` method invalidates downstream cached queries precisely.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum NegativeDep {
    MissingSymbol {
        from_module: String,
        name: String,
    },
    MissingModule {
        from_module: String,
        target_module: String,
    },
    MissingExtMethod {
        target_type: String,
        method: String,
    },
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ModuleUpdateDiff {
    pub exports_changed: bool,
    pub changed_bodies: Vec<String>,
    pub added_bodies: Vec<String>,
    pub removed_bodies: Vec<String>,
    pub invalidated_negative_deps: Vec<NegativeDep>,
}

/// Order-independent incremental export & skeleton index over a set of package modules.
#[derive(Debug, Default)]
pub struct IncrementalPackageIndex {
    sources: BTreeMap<String, String>,
    trees: BTreeMap<String, ModuleItemTree>,
    exports: BTreeMap<String, BTreeMap<String, ExportEntry>>,
    negative_deps: BTreeSet<NegativeDep>,
}

impl IncrementalPackageIndex {
    pub fn new() -> Self {
        Self::default()
    }

    /// Register source text for `module_id` lazily (performs zero scanning until demanded).
    pub fn register_source(&mut self, module_id: impl Into<String>, source: impl Into<String>) {
        let id = module_id.into();
        self.sources.insert(id.clone(), source.into());
        self.trees.remove(&id);
        self.exports.remove(&id);
    }

    pub fn scanned_modules(&self) -> Vec<String> {
        self.trees.keys().cloned().collect()
    }

    pub fn negative_deps(&self) -> &BTreeSet<NegativeDep> {
        &self.negative_deps
    }

    pub fn ensure_module_scanned(&mut self, module_id: &str) -> Result<&ModuleItemTree, Diagnostic> {
        if !self.trees.contains_key(module_id) {
            let src = self.sources.get(module_id).ok_or_else(|| {
                Diagnostic::new(
                    Stage::Bind,
                    "source.module-not-found",
                    format!("module `{module_id}` is not registered"),
                    Span { start: 0, end: 0 },
                )
            })?;
            let tree = scan_module_item_tree(module_id, src)?;
            let exp = build_export_map(module_id, &tree);
            self.trees.insert(module_id.to_string(), tree);
            self.exports.insert(module_id.to_string(), exp);
        }
        Ok(&self.trees[module_id])
    }

    pub fn exports_of(&mut self, module_id: &str) -> Result<BTreeMap<String, ExportEntry>, Diagnostic> {
        self.ensure_module_scanned(module_id)?;
        Ok(self.exports.get(module_id).cloned().unwrap_or_default())
    }

    /// Resolve an identifier visible inside `from_module` (local declarations first,
    /// then imported modules scanned strictly on demand). Records a [`NegativeDep`]
    /// if absent.
    pub fn resolve_symbol(
        &mut self,
        from_module: &str,
        name: &str,
    ) -> Result<Option<ExportEntry>, Diagnostic> {
        self.ensure_module_scanned(from_module)?;
        if let Some(entry) = self.exports.get(from_module).and_then(|m| m.get(name)) {
            return Ok(Some(entry.clone()));
        }
        let uses = self.trees[from_module].uses.clone();
        for u in uses {
            let mod_id = u.module_path.join(".");
            let imports_name = u.symbols.is_empty()
                || u.symbols.iter().any(|s| s == name)
                || u.alias.as_deref() == Some(name);
            if !imports_name {
                continue;
            }
            if !self.sources.contains_key(&mod_id) {
                self.negative_deps.insert(NegativeDep::MissingModule {
                    from_module: from_module.to_string(),
                    target_module: mod_id,
                });
                continue;
            }
            self.ensure_module_scanned(&mod_id)?;
            if let Some(entry) = self.exports.get(&mod_id).and_then(|m| m.get(name)) {
                return Ok(Some(entry.clone()));
            }
        }
        self.negative_deps.insert(NegativeDep::MissingSymbol {
            from_module: from_module.to_string(),
            name: name.to_string(),
        });
        Ok(None)
    }

    /// Resolve `ext <target_type>` method across `search_modules` in canonical order
    /// (`G-ORD`: result does not depend on input slice ordering).
    pub fn resolve_ext_method(
        &mut self,
        target_type: &str,
        method: &str,
        search_modules: &[&str],
    ) -> Result<Option<(String, FnSkeleton)>, Diagnostic> {
        let mut sorted: Vec<String> = search_modules.iter().map(|s| (*s).to_string()).collect();
        sorted.sort();
        sorted.dedup();
        for mod_id in sorted {
            if !self.sources.contains_key(&mod_id) {
                continue;
            }
            self.ensure_module_scanned(&mod_id)?;
            for item in &self.trees[&mod_id].items {
                if let TopItemSkeleton::Ext(ext) = item {
                    if ext.target == target_type {
                        if let Some(m) = ext.methods.iter().find(|m| m.name == method) {
                            return Ok(Some((mod_id, m.clone())));
                        }
                    }
                }
            }
        }
        self.negative_deps.insert(NegativeDep::MissingExtMethod {
            target_type: target_type.to_string(),
            method: method.to_string(),
        });
        Ok(None)
    }

    /// Re-scan ONLY `module_id` and return exact signature/body diffs plus any
    /// previously-recorded negative dependencies invalidated by this update.
    pub fn update_source(
        &mut self,
        module_id: &str,
        new_source: impl Into<String>,
    ) -> Result<ModuleUpdateDiff, Diagnostic> {
        let new_src = new_source.into();
        let new_tree = scan_module_item_tree(module_id, &new_src)?;
        let new_exports = build_export_map(module_id, &new_tree);
        let new_bodies = new_tree.body_hashes();

        let old_exports = self.exports.get(module_id);
        let old_bodies = self.trees.get(module_id).map(|t| t.body_hashes());

        let exports_changed = match old_exports {
            Some(prev) => prev != &new_exports,
            None => true,
        };

        let mut changed_bodies = Vec::new();
        let mut added_bodies = Vec::new();
        let mut removed_bodies = Vec::new();
        if let Some(prev_bodies) = old_bodies {
            for (k, v) in &new_bodies {
                match prev_bodies.get(k) {
                    Some(pv) if pv != v => changed_bodies.push(k.clone()),
                    None => added_bodies.push(k.clone()),
                    _ => {}
                }
            }
            for k in prev_bodies.keys() {
                if !new_bodies.contains_key(k) {
                    removed_bodies.push(k.clone());
                }
            }
        } else {
            added_bodies.extend(new_bodies.keys().cloned());
        }

        let mut invalidated_negative_deps = Vec::new();
        for dep in &self.negative_deps {
            let hits = match dep {
                NegativeDep::MissingModule { target_module, .. } => target_module == module_id,
                NegativeDep::MissingSymbol { name, .. } => new_exports.contains_key(name),
                NegativeDep::MissingExtMethod {
                    target_type,
                    method,
                } => new_tree.items.iter().any(|item| {
                    matches!(
                        item,
                        TopItemSkeleton::Ext(ext)
                            if ext.target == *target_type
                                && ext.methods.iter().any(|m| m.name == *method)
                    )
                }),
            };
            if hits {
                invalidated_negative_deps.push(dep.clone());
            }
        }
        for dep in &invalidated_negative_deps {
            self.negative_deps.remove(dep);
        }

        self.sources.insert(module_id.to_string(), new_src);
        self.trees.insert(module_id.to_string(), new_tree);
        self.exports.insert(module_id.to_string(), new_exports);

        Ok(ModuleUpdateDiff {
            exports_changed,
            changed_bodies,
            added_bodies,
            removed_bodies,
            invalidated_negative_deps,
        })
    }
}

fn build_export_map(module_id: &str, tree: &ModuleItemTree) -> BTreeMap<String, ExportEntry> {
    let mut map = BTreeMap::new();
    for item in &tree.items {
        let entry = match item {
            TopItemSkeleton::Fn(f) => ExportEntry {
                module_id: module_id.to_string(),
                name: f.name.clone(),
                kind: ExportKind::Fn,
                is_pub: f.is_pub,
                span: f.header_span,
                signature_hash: f.header_hash,
            },
            TopItemSkeleton::Type(t) => ExportEntry {
                module_id: module_id.to_string(),
                name: t.name.clone(),
                kind: ExportKind::Type,
                is_pub: t.is_pub,
                span: t.head_span,
                signature_hash: t.header_hash,
            },
            TopItemSkeleton::Enum(e) => ExportEntry {
                module_id: module_id.to_string(),
                name: e.name.clone(),
                kind: ExportKind::Enum,
                is_pub: e.is_pub,
                span: e.head_span,
                signature_hash: e.header_hash,
            },
            TopItemSkeleton::Spec(s) => ExportEntry {
                module_id: module_id.to_string(),
                name: s.name.clone(),
                kind: ExportKind::Spec,
                is_pub: s.is_pub,
                span: s.head_span,
                signature_hash: s.header_hash,
            },
            TopItemSkeleton::Global(g) => ExportEntry {
                module_id: module_id.to_string(),
                name: g.name.clone(),
                kind: ExportKind::Global,
                is_pub: g.is_pub,
                span: g.span,
                signature_hash: g.content_hash,
            },
            TopItemSkeleton::Style(st) => ExportEntry {
                module_id: module_id.to_string(),
                name: st.name.clone(),
                kind: ExportKind::Style,
                is_pub: st.is_pub,
                span: st.span,
                signature_hash: st.content_hash,
            },
            TopItemSkeleton::Store(s) => ExportEntry {
                module_id: module_id.to_string(),
                name: s.name.clone(),
                kind: ExportKind::Store,
                is_pub: s.is_pub,
                span: s.head_span,
                signature_hash: s.header_hash,
            },
            TopItemSkeleton::Component(c) => ExportEntry {
                module_id: module_id.to_string(),
                name: c.name.clone(),
                kind: ExportKind::Component,
                is_pub: c.is_pub,
                span: c.head_span,
                signature_hash: c.header_hash,
            },
            TopItemSkeleton::Ext(_) => continue,
        };
        map.entry(entry.name.clone()).or_insert(entry);
    }
    map
}

/// Per-component unstubbed model-field usage hints so `admit_typed_model_data`
/// promotes the exact same `view_data` fields in `LazyStartup` and `SingleHandler`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModelDataLazyHint {
    /// Fields directly assigned via `.field = ...` (not `==`, not `.push(...)`) across all unstubbed handlers.
    pub assigned_fields: BTreeSet<String>,
    /// Fields iterated via `for ... in .field` across all unstubbed handlers.
    pub handler_iterated_fields: BTreeSet<String>,
    /// Fields iterated via `for ... in .field` across unstubbed `view` / `named_views`.
    pub view_iterated_fields: BTreeSet<String>,
}

/// Frozen `legacy_record_lists::infer_built_lists` element type captured at `LazyStartup`
/// and replayed verbatim in `SingleHandler` so deferred handlers never diverge from startup cells.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FrozenListElementHint {
    /// Bare list inferred as `List<scalar>` (e.g. `"int"`, `"str"`, `"bool"`, `"float"`, `"f64"`).
    Scalar(String),
    /// Bare list inferred as `List<inferred_record>` with ordered `(field_name, scalar_word)` fields.
    Record(Vec<(String, String)>),
    /// Bare list kept dynamic (`List<Dyn>`).
    Dynamic,
}

/// Phase 2 (`SP2-C`): Package-wide lexical hints computed once from full unstubbed sources
/// so `LazyStartup` and on-demand `SingleHandler` agree bit-for-bit on `SourceProfile`,
/// text/int helper grafting, HTTP worker requirement, and component `Model` queue fields.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PackageLazyHints {
    pub uses_text_split: bool,
    pub uses_checked_text_methods: bool,
    pub needs_linked_text_predicates: bool,
    pub uses_substr: bool,
    pub uses_http: bool,
    pub force_auto_profile: bool,
    /// `(module_key, component_name) -> (outbound, focus, navigation)`.
    pub component_queues: BTreeMap<(String, String), (bool, bool, bool)>,
    /// `(module_key, component_name) -> (mutated_fields, used_fields)` from unstubbed handlers + imported stores.
    pub view_data_overrides: BTreeMap<(String, String), (BTreeSet<String>, BTreeSet<String>)>,
    /// `(module_key, component_name) -> ModelDataLazyHint` from unstubbed handlers + imported stores + views.
    pub model_data_hints: BTreeMap<(String, String), ModelDataLazyHint>,
    /// `(module_key, component_name) -> (field_name -> FrozenListElementHint)` captured from `LazyStartup`.
    pub frozen_built_lists: BTreeMap<(String, String), BTreeMap<String, FrozenListElementHint>>,
}

/// Scan bare `.Message(...)` calls inside a store handler body while ignoring comments and strings.
pub fn scan_dot_message_calls_in_body(body: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let bytes = body.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    while i < len {
        match bytes[i] {
            b'/' if i + 1 < len && bytes[i + 1] == b'/' => {
                i += 2;
                while i < len && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if i + 1 < len && bytes[i + 1] == b'*' => {
                i += 2;
                while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                    i += 1;
                }
                i = (i + 2).min(len);
            }
            b'"' => {
                i += 1;
                let mut esc = false;
                while i < len {
                    let c = bytes[i];
                    i += 1;
                    if esc {
                        esc = false;
                    } else if c == b'\\' {
                        esc = true;
                    } else if c == b'"' {
                        break;
                    }
                }
            }
            b'\'' => {
                i += 1;
                let mut esc = false;
                while i < len {
                    let c = bytes[i];
                    i += 1;
                    if esc {
                        esc = false;
                    } else if c == b'\\' {
                        esc = true;
                    } else if c == b'\'' {
                        break;
                    }
                }
            }
            b'.' => {
                let prev_ident_or_delim = i > 0
                    && (bytes[i - 1].is_ascii_alphanumeric()
                        || bytes[i - 1] == b'_'
                        || bytes[i - 1] == b')'
                        || bytes[i - 1] == b']');
                if !prev_ident_or_delim {
                    let mut j = i + 1;
                    while j < len && bytes[j].is_ascii_whitespace() {
                        j += 1;
                    }
                    if j < len && bytes[j].is_ascii_uppercase() {
                        let m_start = j;
                        j += 1;
                        while j < len && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
                            j += 1;
                        }
                        let m_end = j;
                        while j < len && bytes[j].is_ascii_whitespace() {
                            j += 1;
                        }
                        if j < len && bytes[j] == b'(' {
                            out.insert(body[m_start..m_end].to_string());
                        }
                    }
                }
                i += 1;
            }
            _ => i += 1,
        }
    }
    out
}

/// Scan `<alias>.<HandlerName>(` calls inside a handler body while ignoring comments and strings.
pub fn scan_store_calls_in_body(body: &str, aliases: &[&str]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let bytes = body.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    while i < len {
        match bytes[i] {
            b'/' if i + 1 < len && bytes[i + 1] == b'/' => {
                i += 2;
                while i < len && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if i + 1 < len && bytes[i + 1] == b'*' => {
                i += 2;
                while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                    i += 1;
                }
                i = (i + 2).min(len);
            }
            b'"' => {
                i += 1;
                let mut esc = false;
                while i < len {
                    let c = bytes[i];
                    i += 1;
                    if esc {
                        esc = false;
                    } else if c == b'\\' {
                        esc = true;
                    } else if c == b'"' {
                        break;
                    }
                }
            }
            b'\'' => {
                i += 1;
                let mut esc = false;
                while i < len {
                    let c = bytes[i];
                    i += 1;
                    if esc {
                        esc = false;
                    } else if c == b'\\' {
                        esc = true;
                    } else if c == b'\'' {
                        break;
                    }
                }
            }
            b if b.is_ascii_alphabetic() || b == b'_' => {
                let start = i;
                i += 1;
                while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let word = &body[start..i];
                let prev_is_dot = start > 0 && bytes[start - 1] == b'.';
                if !prev_is_dot && aliases.contains(&word) {
                    let mut j = i;
                    while j < len && bytes[j].is_ascii_whitespace() {
                        j += 1;
                    }
                    if j < len && bytes[j] == b'.' {
                        j += 1;
                        while j < len && bytes[j].is_ascii_whitespace() {
                            j += 1;
                        }
                        if j < len && bytes[j].is_ascii_uppercase() {
                            let m_start = j;
                            j += 1;
                            while j < len && (bytes[j].is_ascii_alphanumeric() || bytes[j] == b'_') {
                                j += 1;
                            }
                            let m_end = j;
                            while j < len && bytes[j].is_ascii_whitespace() {
                                j += 1;
                            }
                            if j < len && bytes[j] == b'(' {
                                out.insert(body[m_start..m_end].to_string());
                            }
                        }
                    }
                }
            }
            _ => i += 1,
        }
    }
    out
}

fn scan_channel_param_names(header: &str) -> Vec<String> {
    let mut out = Vec::new();
    let Some(open) = header.find('(') else {
        return out;
    };
    let Some(close) = header.rfind(')') else {
        return out;
    };
    if close <= open {
        return out;
    }
    for part in header[open + 1..close].split(',') {
        let p = part.split('=').next().unwrap_or("").trim();
        let tokens: Vec<&str> = p
            .split(|c: char| c.is_whitespace() || c == ':')
            .filter(|s| !s.is_empty())
            .collect();
        if tokens.len() >= 2 && tokens.last() == Some(&"msg") {
            out.push(tokens[0].to_string());
        }
    }
    out
}

fn scan_queue_flags_in_body(body: &str, channel_params: &[String]) -> (bool, bool, bool) {
    let mut outbound = false;
    let mut focus = false;
    let mut navigation = false;
    let bytes = body.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    while i < len {
        match bytes[i] {
            b'/' if i + 1 < len && bytes[i + 1] == b'/' => {
                i += 2;
                while i < len && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if i + 1 < len && bytes[i + 1] == b'*' => {
                i += 2;
                while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                    i += 1;
                }
                i = (i + 2).min(len);
            }
            b'"' => {
                i += 1;
                let mut esc = false;
                while i < len {
                    let c = bytes[i];
                    i += 1;
                    if esc {
                        esc = false;
                    } else if c == b'\\' {
                        esc = true;
                    } else if c == b'"' {
                        break;
                    }
                }
            }
            b'\'' => {
                i += 1;
                let mut esc = false;
                while i < len {
                    let c = bytes[i];
                    i += 1;
                    if esc {
                        esc = false;
                    } else if c == b'\\' {
                        esc = true;
                    } else if c == b'\'' {
                        break;
                    }
                }
            }
            b'.' => {
                let mut j = i + 1;
                while j < len && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if j < len && bytes[j] == b'"' {
                    outbound = true;
                }
                i += 1;
            }
            b if b.is_ascii_alphabetic() || b == b'_' => {
                let start = i;
                i += 1;
                while i < len && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let word = &body[start..i];
                let prev_is_dot = start > 0 && bytes[start - 1] == b'.';
                let mut j = i;
                while j < len && bytes[j].is_ascii_whitespace() {
                    j += 1;
                }
                if !prev_is_dot {
                    if word == "focus"
                        && j < len
                        && (bytes[j] == b'(' || bytes[j] == b'"')
                    {
                        focus = true;
                    } else if word == "navigate"
                        && j < len
                        && (bytes[j] == b'(' || bytes[j] == b'"')
                    {
                        navigation = true;
                    } else if j < len
                        && bytes[j] == b'('
                        && channel_params.iter().any(|p| p == word)
                    {
                        outbound = true;
                    }
                } else {
                    let mut recv_end = start - 1;
                    while recv_end > 0 && bytes[recv_end - 1].is_ascii_whitespace() {
                        recv_end -= 1;
                    }
                    let mut recv_start = recv_end;
                    while recv_start > 0
                        && (bytes[recv_start - 1].is_ascii_alphanumeric()
                            || bytes[recv_start - 1] == b'_')
                    {
                        recv_start -= 1;
                    }
                    let receiver = &body[recv_start..recv_end];
                    if receiver == "ui"
                        && word == "focus"
                        && j < len
                        && (bytes[j] == b'(' || bytes[j] == b'"')
                    {
                        focus = true;
                    } else if receiver == "router"
                        && matches!(word, "push" | "back")
                        && j < len
                        && bytes[j] == b'('
                    {
                        navigation = true;
                    }
                }
            }
            _ => i += 1,
        }
    }
    (outbound, focus, navigation)
}

fn scan_view_data_usage_in_body(
    body: &str,
    store_prefix: &str,
    mutated: &mut BTreeSet<String>,
    used: &mut BTreeSet<String>,
) {
    let bytes = body.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let skip_ws = |mut pos: usize| -> usize {
        while pos < len && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        pos
    };
    let read_ident = |start: usize| -> Option<(&str, usize)> {
        if start >= len || !(bytes[start].is_ascii_alphabetic() || bytes[start] == b'_') {
            return None;
        }
        let mut end = start + 1;
        while end < len && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_') {
            end += 1;
        }
        Some((&body[start..end], end))
    };
    while i < len {
        match bytes[i] {
            b'/' if i + 1 < len && bytes[i + 1] == b'/' => {
                i += 2;
                while i < len && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if i + 1 < len && bytes[i + 1] == b'*' => {
                i += 2;
                while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                    i += 1;
                }
                i = (i + 2).min(len);
            }
            b'"' => {
                i += 1;
                let mut esc = false;
                while i < len {
                    let c = bytes[i];
                    i += 1;
                    if esc {
                        esc = false;
                    } else if c == b'\\' {
                        esc = true;
                    } else if c == b'"' {
                        break;
                    }
                }
            }
            b'\'' => {
                i += 1;
                let mut esc = false;
                while i < len {
                    let c = bytes[i];
                    i += 1;
                    if esc {
                        esc = false;
                    } else if c == b'\\' {
                        esc = true;
                    } else if c == b'\'' {
                        break;
                    }
                }
            }
            b'.' => {
                let has_recv = i > 0
                    && (bytes[i - 1].is_ascii_alphanumeric()
                        || bytes[i - 1] == b'_'
                        || bytes[i - 1] == b')'
                        || bytes[i - 1] == b']');
                if has_recv {
                    i += 1;
                    continue;
                }
                let id_start = skip_ws(i + 1);
                let Some((ident, id_end)) = read_ident(id_start) else {
                    i += 1;
                    continue;
                };
                let (field_name, cursor) = if store_prefix.is_empty() && ident == "store" {
                    let after_store = skip_ws(id_end);
                    if after_store < len && bytes[after_store] == b'.' {
                        let sub_start = skip_ws(after_store + 1);
                        if let Some((sub, sub_end)) = read_ident(sub_start) {
                            (format!("st_{sub}"), sub_end)
                        } else {
                            i = id_end;
                            continue;
                        }
                    } else {
                        i = id_end;
                        continue;
                    }
                } else {
                    (format!("{store_prefix}{ident}"), id_end)
                };
                let mut p = skip_ws(cursor);
                if p < len && bytes[p] == b'(' {
                    i = cursor;
                    continue;
                }
                used.insert(field_name.clone());
                loop {
                    p = skip_ws(p);
                    if p < len && bytes[p] == b'[' {
                        let mut depth = 1usize;
                        p += 1;
                        while p < len && depth > 0 {
                            match bytes[p] {
                                b'[' => {
                                    depth += 1;
                                    p += 1;
                                }
                                b']' => {
                                    depth -= 1;
                                    p += 1;
                                }
                                b'"' | b'\'' => {
                                    let q = bytes[p];
                                    p += 1;
                                    let mut esc = false;
                                    while p < len {
                                        let c = bytes[p];
                                        p += 1;
                                        if esc {
                                            esc = false;
                                        } else if c == b'\\' {
                                            esc = true;
                                        } else if c == q {
                                            break;
                                        }
                                    }
                                }
                                _ => p += 1,
                            }
                        }
                    } else if p < len && bytes[p] == b'.' {
                        let m_start = skip_ws(p + 1);
                        let Some((member, m_end)) = read_ident(m_start) else {
                            break;
                        };
                        let after_m = skip_ws(m_end);
                        if matches!(member, "push" | "pop" | "clear" | "remove" | "insert" | "set")
                            && after_m < len
                            && bytes[after_m] == b'('
                        {
                            mutated.insert(field_name.clone());
                            break;
                        }
                        p = m_end;
                    } else {
                        break;
                    }
                }
                p = skip_ws(p);
                if p < len {
                    let is_assign = (bytes[p] == b'=' && bytes.get(p + 1) != Some(&b'='))
                        || (matches!(bytes[p], b'+' | b'-' | b'*' | b'/')
                            && bytes.get(p + 1) == Some(&b'='));
                    if is_assign {
                        mutated.insert(field_name);
                    }
                }
                i = cursor;
            }
            _ => i += 1,
        }
    }
}

fn scan_model_data_in_body(
    body: &str,
    store_prefix: &str,
    assigned: &mut BTreeSet<String>,
    iterated: &mut BTreeSet<String>,
    scan_assigns: bool,
) {
    let bytes = body.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    let is_ident_byte = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let skip_ws = |mut pos: usize| -> usize {
        while pos < len && bytes[pos].is_ascii_whitespace() {
            pos += 1;
        }
        pos
    };
    let read_ident = |start: usize| -> Option<(&str, usize)> {
        if start >= len || !(bytes[start].is_ascii_alphabetic() || bytes[start] == b'_') {
            return None;
        }
        let mut end = start + 1;
        while end < len && is_ident_byte(bytes[end]) {
            end += 1;
        }
        Some((&body[start..end], end))
    };
    let read_model_field = |dot_pos: usize| -> Option<(String, usize)> {
        let id_start = skip_ws(dot_pos + 1);
        let (ident, id_end) = read_ident(id_start)?;
        if store_prefix.is_empty() && ident == "store" {
            let after_store = skip_ws(id_end);
            if after_store < len && bytes[after_store] == b'.' {
                let sub_start = skip_ws(after_store + 1);
                let (sub, sub_end) = read_ident(sub_start)?;
                return Some((format!("st_{sub}"), sub_end));
            }
            return None;
        }
        Some((format!("{store_prefix}{ident}"), id_end))
    };
    while i < len {
        match bytes[i] {
            b'/' if i + 1 < len && bytes[i + 1] == b'/' => {
                i += 2;
                while i < len && bytes[i] != b'\n' {
                    i += 1;
                }
            }
            b'/' if i + 1 < len && bytes[i + 1] == b'*' => {
                i += 2;
                while i + 1 < len && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                    i += 1;
                }
                i = (i + 2).min(len);
            }
            b'"' | b'\'' => {
                let q = bytes[i];
                i += 1;
                let mut esc = false;
                while i < len {
                    let c = bytes[i];
                    i += 1;
                    if esc {
                        esc = false;
                    } else if c == b'\\' {
                        esc = true;
                    } else if c == q {
                        break;
                    }
                }
            }
            b'f' if i + 3 <= len
                && &bytes[i..i + 3] == b"for"
                && (i == 0 || !is_ident_byte(bytes[i - 1]))
                && (i + 3 == len || !is_ident_byte(bytes[i + 3])) =>
            {
                let mut p = skip_ws(i + 3);
                let mut found_in = false;
                while p < len {
                    match bytes[p] {
                        b'{' | b';' | b'\n' => break,
                        b',' => {
                            p = skip_ws(p + 1);
                        }
                        _ => {
                            if let Some((word, end)) = read_ident(p) {
                                if word == "in" {
                                    p = skip_ws(end);
                                    found_in = true;
                                    break;
                                }
                                p = skip_ws(end);
                            } else {
                                break;
                            }
                        }
                    }
                }
                if found_in && p < len && bytes[p] == b'.' {
                    if let Some((field_name, end)) = read_model_field(p) {
                        let after = skip_ws(end);
                        if !(after < len && matches!(bytes[after], b'(' | b'[' | b'.')) {
                            iterated.insert(field_name);
                        }
                        i = end;
                        continue;
                    }
                }
                i += 3;
            }
            b'.' if scan_assigns => {
                let has_recv = i > 0
                    && (is_ident_byte(bytes[i - 1])
                        || bytes[i - 1] == b')'
                        || bytes[i - 1] == b']');
                if has_recv {
                    i += 1;
                    continue;
                }
                let Some((field_name, cursor)) = read_model_field(i) else {
                    i += 1;
                    continue;
                };
                let p = skip_ws(cursor);
                if p < len && bytes[p] == b'=' && bytes.get(p + 1) != Some(&b'=') {
                    assigned.insert(field_name);
                }
                i = cursor;
            }
            _ => i += 1,
        }
    }
}

/// Resolve an imported store's `module_key` from a component module's `use` statements.
fn resolve_imported_store_module<'a>(
    comp_module: &str,
    u: &UseSkeleton,
    trees: &'a BTreeMap<String, ModuleItemTree>,
) -> Option<(&'a str, &'a StoreSkeleton)> {
    let comp_pkg = comp_module.split("::").next().unwrap_or("");
    let candidate_key = match u.module_path.as_slice() {
        [mod_name] => format!("{comp_pkg}::{mod_name}"),
        [pkg, mod_name] => format!("{pkg}::{mod_name}"),
        _ => return None,
    };
    let tree = trees.get(&candidate_key)?;
    for sym in &u.symbols {
        if let Some(store) = tree.store(sym) {
            return Some((tree.module_id.as_str(), store));
        }
    }
    None
}

/// Compute [`PackageLazyHints`] from full unstubbed package inputs.
pub fn scan_package_lazy_hints(inputs: &[super::packages::PackageModuleInput]) -> PackageLazyHints {
    let mut hints = PackageLazyHints::default();
    hints.uses_text_split = inputs.iter().any(|unit| {
        unit.source.match_indices(".split").any(|(index, name)| {
            unit.source[index + name.len()..]
                .trim_start()
                .starts_with('(')
        })
    });
    hints.uses_substr = inputs.iter().any(|unit| unit.source.contains(".substr("));
    hints.needs_linked_text_predicates = inputs
        .iter()
        .any(|unit| super::adapter::needs_linked_text_predicates(&unit.source));
    hints.uses_checked_text_methods = hints.uses_text_split
        || inputs.iter().any(|unit| {
            super::adapter::needs_text_predicates(&unit.source)
                || [".to_lower", ".lower"].into_iter().any(|method| {
                    unit.source.match_indices(method).any(|(index, name)| {
                        unit.source[index + name.len()..]
                            .trim_start()
                            .starts_with('(')
                    })
                })
        });
    // An import alone can belong to a different rendering target. Only a
    // linked API unit or an actual HTTP reference requires an HTTP owner.
    hints.uses_http = inputs.iter().any(|unit| {
        (unit.package == "back" && unit.id == "api")
            || unit.source.contains("Http.")
            || unit.source.contains("auto:back:")
    });

    let mut trees = BTreeMap::new();
    let mut sources: BTreeMap<String, &str> = BTreeMap::new();
    let mut has_legacy_widget = false;
    let mut has_float_token = false;
    let mut has_collection_token = false;
    for unit in inputs {
        let key = super::packages::unit_key(&unit.package, &unit.id);
        sources.insert(key.clone(), unit.source.as_str());
        if let Ok(tree) = scan_module_item_tree(&key, &unit.source) {
            for item in &tree.items {
                if let TopItemSkeleton::Component(c) = item {
                    if c.kind == ComponentKind::Widget {
                        has_legacy_widget = true;
                    }
                }
            }
            trees.insert(key, tree);
        }
        if unit.source.contains("[]")
            || unit.source.contains("List<")
            || unit.source.contains("Option<")
            || unit.source.contains("Map<")
            || unit.source.contains("Future<")
            || unit.source.contains("u64")
            || unit.source.contains("i64")
        {
            has_collection_token = true;
        }
        if unit.source.contains("float")
            || unit.source.contains("f32")
            || unit.source.contains("f64")
        {
            has_float_token = true;
        }
    }
    hints.force_auto_profile =
        hints.uses_checked_text_methods || has_collection_token || (has_legacy_widget && has_float_token);

    for (mod_key, tree) in &trees {
        let mod_src = sources.get(mod_key).copied().unwrap_or("");
        let mut imported_stores = Vec::new();
        for u in &tree.uses {
            if let Some((store_mod, store)) = resolve_imported_store_module(mod_key, u, &trees) {
                imported_stores.push((store_mod, store));
            }
        }
        for item in &tree.items {
            let TopItemSkeleton::Component(comp) = item else {
                continue;
            };
            let chan_params = scan_channel_param_names(comp.head_span.slice(mod_src));
            let mut outbound = false;
            let mut focus = false;
            let mut navigation = false;
            let mut vd_mutated = BTreeSet::new();
            let mut vd_used = BTreeSet::new();
            let mut md_hint = ModelDataLazyHint::default();
            for h in &comp.handlers {
                let body = h.body.span.slice(mod_src);
                let (o, f, n) = scan_queue_flags_in_body(body, &chan_params);
                // A declared message without a local handler is an outbound
                // send. Its queue must exist before the sender is compiled.
                outbound |= o
                    || scan_dot_message_calls_in_body(body).iter().any(|name| {
                        !comp.handlers.iter().any(|handler| &handler.message == name)
                            && comp.msg.as_ref().is_some_and(|msg| {
                                msg.span
                                    .slice(mod_src)
                                    .split(|c: char| !c.is_alphanumeric() && c != '_')
                                    .any(|word| word == name)
                            })
                    });
                focus |= f;
                navigation |= n;
                scan_view_data_usage_in_body(body, "", &mut vd_mutated, &mut vd_used);
                scan_model_data_in_body(
                    body,
                    "",
                    &mut md_hint.assigned_fields,
                    &mut md_hint.handler_iterated_fields,
                    true,
                );
            }
            for (store_mod, store) in &imported_stores {
                let s_src = sources.get(*store_mod).copied().unwrap_or("");
                for h in &store.handlers {
                    let body = h.body.span.slice(s_src);
                    let (o, f, n) = scan_queue_flags_in_body(body, &[]);
                    outbound |= o;
                    focus |= f;
                    navigation |= n;
                    scan_view_data_usage_in_body(body, "st_", &mut vd_mutated, &mut vd_used);
                    scan_model_data_in_body(
                        body,
                        "st_",
                        &mut md_hint.assigned_fields,
                        &mut md_hint.handler_iterated_fields,
                        true,
                    );
                }
            }
            for view_block in comp
                .view
                .iter()
                .chain(comp.named_views.iter().map(|(_, b)| b))
            {
                let mut unused = BTreeSet::new();
                scan_model_data_in_body(
                    view_block.span.slice(mod_src),
                    "",
                    &mut unused,
                    &mut md_hint.view_iterated_fields,
                    false,
                );
            }
            hints
                .component_queues
                .insert((mod_key.clone(), comp.name.clone()), (outbound, focus, navigation));
            if !vd_mutated.is_empty() || !vd_used.is_empty() {
                hints
                    .view_data_overrides
                    .insert((mod_key.clone(), comp.name.clone()), (vd_mutated, vd_used));
            }
            if !md_hint.assigned_fields.is_empty()
                || !md_hint.handler_iterated_fields.is_empty()
                || !md_hint.view_iterated_fields.is_empty()
            {
                hints
                    .model_data_hints
                    .insert((mod_key.clone(), comp.name.clone()), md_hint);
            }
        }
    }
    hints
}

/// Returns `true` if a component handler arm is a tiny stateless channel callback / forwarder
/// that should remain eager (no `store.` call, small single-line or simple forwarding body).
pub fn is_stateless_callback_handler(handler: &HandlerSkeleton, body: &str) -> bool {
    if !handler.has_braces {
        return true;
    }
    if !scan_store_calls_in_body(body, &["store", "self"]).is_empty() {
        return false;
    }
    let trimmed = body.trim().trim_start_matches('{').trim_end_matches('}').trim();
    trimmed.is_empty()
        || (!trimmed.contains('\n') && !trimmed.contains('.') && trimmed.contains('('))
}

/// Compute the transitive store-handler closure and deterministic SHA-256 hash for a set of
/// seed component handlers (`(module_key -> set_of_handler_msgs_to_keep_unstubbed, closure_hash)`).
pub fn compute_handler_store_closure(
    trees: &BTreeMap<String, ModuleItemTree>,
    sources: &BTreeMap<String, &str>,
    seed_module: &str,
    seed_component: &str,
    seed_messages: &BTreeSet<String>,
) -> (BTreeMap<String, BTreeSet<String>>, String) {
    let mut keep_by_mod: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let Some(comp_tree) = trees.get(seed_module) else {
        return (keep_by_mod, ContentHash([0; 32]).to_hex());
    };
    let comp_src = sources.get(seed_module).copied().unwrap_or("");
    let Some(comp) = comp_tree.component(seed_component) else {
        return (keep_by_mod, ContentHash([0; 32]).to_hex());
    };

    let mut imported_stores = Vec::new();
    for u in &comp_tree.uses {
        if let Some((store_mod, store)) = resolve_imported_store_module(seed_module, u, trees) {
            imported_stores.push((store_mod.to_string(), store));
        }
    }

    let mut store_queue: Vec<(String, String)> = Vec::new();
    let mut visited_store_msgs: BTreeSet<(String, String)> = BTreeSet::new();
    let mut hash_records: Vec<String> = Vec::new();

    for seed in seed_messages {
        if let Some(store_msg) = seed.strip_prefix("St_") {
            for (s_mod, store) in &imported_stores {
                if store.handlers.iter().any(|sh| sh.message == store_msg)
                    && visited_store_msgs.insert((s_mod.clone(), store_msg.to_string()))
                {
                    store_queue.push((s_mod.clone(), store_msg.to_string()));
                }
            }
        }
    }
    // A widget may forward to another handler before reaching a store.
    // Keep that call chain in both the stub selection and the cache fingerprint.
    let mut aliases = vec!["store", "self"];
    aliases.extend(imported_stores.iter().map(|(_, store)| store.name.as_str()));
    let mut pending: Vec<_> = seed_messages.iter().cloned().collect();
    let mut visited = BTreeSet::new();
    while let Some(message) = pending.pop() {
        if !visited.insert(message.clone()) {
            continue;
        }
        let Some(h) = comp.handlers.iter().find(|h| h.message == message) else {
            continue;
        };
        pending.extend(scan_dot_message_calls_in_body(h.body.span.slice(comp_src)));
        keep_by_mod
            .entry(seed_module.to_string())
            .or_default()
            .insert(h.message.clone());
        hash_records.push(format!(
            "{seed_module}::{seed_component}::{}={}",
            h.message, h.body.hash
        ));
        let body = h.body.span.slice(comp_src);
        for callee in scan_store_calls_in_body(body, &aliases) {
            for (s_mod, store) in &imported_stores {
                if store.handlers.iter().any(|sh| sh.message == callee)
                    && visited_store_msgs.insert((s_mod.clone(), callee.clone()))
                {
                    store_queue.push((s_mod.clone(), callee.clone()));
                }
            }
        }
    }
    if seed_messages.contains("__VIEW__") {
        let view_slices = comp
            .view
            .iter()
            .chain(comp.named_views.iter().map(|(_, b)| b));
        for v_slice in view_slices {
            for callee in scan_store_calls_in_body(v_slice.span.slice(comp_src), &aliases) {
                for (s_mod, store) in &imported_stores {
                    if store.handlers.iter().any(|sh| sh.message == callee)
                        && visited_store_msgs.insert((s_mod.clone(), callee.clone()))
                    {
                        store_queue.push((s_mod.clone(), callee.clone()));
                    }
                }
            }
        }
    }

    while let Some((s_mod, msg_name)) = store_queue.pop() {
        let Some(s_tree) = trees.get(&s_mod) else {
            continue;
        };
        let s_src = sources.get(&s_mod).copied().unwrap_or("");
        for item in &s_tree.items {
            let TopItemSkeleton::Store(store) = item else {
                continue;
            };
            for sh in &store.handlers {
                if sh.message != msg_name {
                    continue;
                }
                keep_by_mod
                    .entry(s_mod.clone())
                    .or_default()
                    .insert(msg_name.clone());
                hash_records.push(format!(
                    "{s_mod}::{}::{}={}",
                    store.name, sh.message, sh.body.hash
                ));
                let body = sh.body.span.slice(s_src);
                let mut callees = scan_store_calls_in_body(body, &["store", "self"]);
                callees.extend(scan_dot_message_calls_in_body(body));
                for callee in callees {
                    if store.handlers.iter().any(|cand| cand.message == callee)
                        && visited_store_msgs.insert((s_mod.clone(), callee.clone()))
                    {
                        store_queue.push((s_mod.clone(), callee));
                    }
                }
            }
        }
    }

    hash_records.sort();
    let mut joined = String::new();
    for rec in hash_records {
        joined.push_str(&rec);
        joined.push('\n');
    }
    let closure_hash = sha256(joined.as_bytes()).to_hex();
    (keep_by_mod, closure_hash)
}

fn is_style_ident(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .enumerate()
            .all(|(i, b)| b == b'_' || b.is_ascii_alphabetic() || (i > 0 && b.is_ascii_digit()))
}

fn extract_quoted_style_literal(tail: &str) -> Option<String> {
    let v = tail.trim();
    if !v.starts_with('"') {
        return None;
    }
    let bytes = v.as_bytes();
    let mut i = 1;
    let mut escaped = false;
    while i < bytes.len() {
        let ch = v[i..].chars().next()?;
        let cur = i;
        i += ch.len_utf8();
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' => escaped = true,
            '"' => {
                let after = v[cur + 1..].trim_start();
                if !after.is_empty() && !after.starts_with("//") {
                    return None;
                }
                return Some(v[..=cur].to_string());
            }
            _ => {}
        }
    }
    None
}

fn split_outside_quotes(text: &str, sep: char) -> Option<Vec<String>> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut escaped = false;
    for ch in text.chars() {
        if escaped {
            escaped = false;
            cur.push(ch);
            continue;
        }
        match ch {
            '\\' if in_quotes => {
                escaped = true;
                cur.push(ch);
            }
            '"' => {
                in_quotes = !in_quotes;
                cur.push(ch);
            }
            c if c == sep && !in_quotes => {
                out.push(std::mem::take(&mut cur));
            }
            c => cur.push(c),
        }
    }
    if in_quotes {
        return None;
    }
    out.push(cur);
    Some(out)
}

fn strip_line_comment_outside_quotes(text: &str) -> &str {
    let bytes = text.as_bytes();
    let mut i = 0;
    let mut in_quotes = false;
    let mut escaped = false;
    while i < bytes.len() {
        let ch = bytes[i];
        if in_quotes {
            if escaped {
                escaped = false;
            } else if ch == b'\\' {
                escaped = true;
            } else if ch == b'"' {
                in_quotes = false;
            }
            i += 1;
            continue;
        }
        if ch == b'"' {
            in_quotes = true;
            i += 1;
            continue;
        }
        if ch == b'/' && bytes.get(i + 1) == Some(&b'/') {
            return &text[..i];
        }
        i += 1;
    }
    text
}

fn find_matching_paren_outside_quotes(text: &str, open_idx: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    if bytes.get(open_idx) != Some(&b'(') {
        return None;
    }
    let mut depth = 0usize;
    let mut in_quotes = false;
    let mut escaped = false;
    let mut i = open_idx;
    while i < bytes.len() {
        let b = bytes[i];
        if in_quotes {
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                in_quotes = false;
            }
            i += 1;
            continue;
        }
        match b {
            b'"' => in_quotes = true,
            b'(' => depth += 1,
            b')' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn split_once_outside_quotes(text: &str, sep: char) -> Option<(&str, &str)> {
    let mut in_quotes = false;
    let mut escaped = false;
    for (idx, ch) in text.char_indices() {
        if escaped {
            escaped = false;
            continue;
        }
        match ch {
            '\\' if in_quotes => escaped = true,
            '"' => in_quotes = !in_quotes,
            c if c == sep && !in_quotes => {
                return Some((&text[..idx], &text[idx + ch.len_utf8()..]));
            }
            _ => {}
        }
    }
    None
}

fn unquote_style_lit(lit: &str) -> String {
    let s = lit.trim();
    s.strip_prefix('"')
        .and_then(|x| x.strip_suffix('"'))
        .unwrap_or(s)
        .to_string()
}

fn parse_style_arg(raw: &str) -> Option<(Option<String>, String)> {
    let t = raw.trim();
    let (key, value) = match split_once_outside_quotes(t, ':') {
        Some((k_raw, v_raw)) => {
            let k = k_raw.trim();
            if !is_style_ident(k) {
                return None;
            }
            (Some(k.to_string()), v_raw.trim())
        }
        None => (None, t),
    };
    Some((key, unquote_style_lit(&extract_quoted_style_literal(value)?)))
}

/// Parse a top-level `style` or `pub style` declaration string into `(name, StyleDefKind)`.
/// Supports literals, identifier aliases, parameterized templates (`p: str = "d"` / `p str = "d"`),
/// and recipe calls (`callee(args)`).
pub fn parse_style_def_decl(decl_text: &str) -> Option<(String, StyleDefKind)> {
    let trimmed = decl_text.trim();
    let after_pub = trimmed
        .strip_prefix("pub")
        .filter(|s| s.starts_with(char::is_whitespace))
        .map(str::trim_start)
        .unwrap_or(trimmed);
    let rest = after_pub.strip_prefix("style")?.trim_start();
    let (head, rhs) = match rest.find('(') {
        Some(open) => {
            // Check whether `=` appears before `(` (meaning `name = callee(args)` instead of template header).
            if let Some(eq_before) = rest[..open].find('=') {
                (&rest[..eq_before], &rest[eq_before + 1..])
            } else {
                let close = find_matching_paren_outside_quotes(rest, open)?;
                let after = &rest[close + 1..];
                let eq_rel = after.find('=')?;
                let eq = close + 1 + eq_rel;
                (&rest[..eq], &rest[eq + 1..])
            }
        }
        None => rest.split_once('=')?,
    };
    let head = head.trim();
    if let Some(open) = head.find('(') {
        let close = head.rfind(')')?;
        if close + 1 != head.len() {
            return None;
        }
        let name = head[..open].trim();
        if !is_style_ident(name) {
            return None;
        }
        let template = extract_quoted_style_literal(rhs)?;
        let mut params = Vec::new();
        for raw in split_outside_quotes(&head[open + 1..close], ',')? {
            let part = raw.trim();
            if part.is_empty() {
                continue;
            }
            let (param_head, default_raw_opt) = match split_once_outside_quotes(part, '=') {
                Some((h, d)) => (h.trim(), Some(d.trim())),
                None => (part, None),
            };
            let (pname, ty) = match param_head.split_once(':') {
                Some((n, t)) => (n.trim(), t.trim()),
                None => {
                    let (n, t) = param_head.split_once(char::is_whitespace)?;
                    (n.trim(), t.trim())
                }
            };
            if !is_style_ident(pname) || (ty != "str" && ty != "Str") {
                return None;
            }
            let default = match default_raw_opt {
                Some(d) => Some(unquote_style_lit(&extract_quoted_style_literal(d)?)),
                None => None,
            };
            params.push((pname.to_string(), default));
        }
        return Some((name.to_string(), StyleDefKind::Template { params, template }));
    }

    let name = head;
    if !is_style_ident(name) {
        return None;
    }
    if let Some(lit) = extract_quoted_style_literal(rhs) {
        return Some((name.to_string(), StyleDefKind::Literal(lit)));
    }
    let rhs_code = strip_line_comment_outside_quotes(rhs).trim();
    if rhs_code.is_empty() {
        return None;
    }
    match rhs_code.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
        Some(0) => None,
        Some(i) if rhs_code[i..].starts_with('(') => {
            let close = find_matching_paren_outside_quotes(rhs_code, i)?;
            if !rhs_code[close + 1..].trim().is_empty() {
                return None;
            }
            let callee = &rhs_code[..i];
            if !is_style_ident(callee) {
                return None;
            }
            Some((
                name.to_string(),
                StyleDefKind::Call {
                    callee: callee.to_string(),
                    args_text: rhs_code[i + 1..close].to_string(),
                },
            ))
        }
        Some(_) => None,
        None => Some((name.to_string(), StyleDefKind::Alias(rhs_code.to_string()))),
    }
}

/// Instantiate a [`StyleDefKind::Template`] with named/positional/default arguments.
/// Returns a quoted string literal `"..."` if all template placeholders expand cleanly.
pub fn instantiate_style_template(
    params: &[(String, Option<String>)],
    template: &str,
    args_text: &str,
) -> Option<String> {
    let mut bound: Vec<Option<String>> = vec![None; params.len()];
    for raw in split_outside_quotes(args_text, ',')? {
        if raw.trim().is_empty() {
            continue;
        }
        let (key, lit) = parse_style_arg(&raw)?;
        match key {
            Some(k) => {
                let i = params.iter().position(|(n, _)| *n == k)?;
                bound[i] = Some(lit);
            }
            None => {
                let i = bound.iter().position(|b| b.is_none())?;
                bound[i] = Some(lit);
            }
        }
    }
    let mut out = template.to_string();
    for ((name, default), value) in params.iter().zip(bound) {
        let value = value.or_else(|| default.clone())?;
        out = out.replace(&format!("{{{name}}}"), &value);
    }
    if out.contains('{') || out.contains('}') {
        None
    } else {
        Some(out)
    }
}

/// Resolve local [`TopItemSkeleton::Style`] items from a Tier A tree against `dep_styles`
/// in declaration order, returning `(resolved_name_and_literal, parametric_local_names)`.
pub fn resolve_local_styles_from_tree(
    tree: &ModuleItemTree,
    dep_styles: &BTreeMap<String, StyleDefKind>,
) -> (Vec<(String, String)>, Vec<String>) {
    let mut known: Vec<(String, StyleDefKind)> = Vec::new();
    let mut resolved: Vec<(String, String)> = Vec::new();
    let mut parametric_locals: Vec<String> = Vec::new();
    for item in &tree.items {
        let TopItemSkeleton::Style(st) = item else {
            continue;
        };
        match &st.def {
            StyleDefKind::Template { .. } => {
                known.push((st.name.clone(), st.def.clone()));
                parametric_locals.push(st.name.clone());
            }
            StyleDefKind::Literal(lit) => {
                known.push((st.name.clone(), st.def.clone()));
                resolved.push((st.name.clone(), lit.clone()));
            }
            StyleDefKind::Alias(target) => {
                let found = known
                    .iter()
                    .rev()
                    .find(|(k, _)| k == target)
                    .map(|(_, d)| d)
                    .or_else(|| dep_styles.get(target))
                    .cloned();
                if let Some(StyleDefKind::Literal(lit)) = found {
                    known.push((st.name.clone(), StyleDefKind::Literal(lit.clone())));
                    resolved.push((st.name.clone(), lit));
                }
            }
            StyleDefKind::Call { callee, args_text } => {
                let found = known
                    .iter()
                    .rev()
                    .find(|(k, _)| k == callee)
                    .map(|(_, d)| d)
                    .or_else(|| dep_styles.get(callee))
                    .cloned();
                if let Some(StyleDefKind::Template { params, template }) = found {
                    if let Some(lit) = instantiate_style_template(&params, &template, args_text) {
                        known.push((st.name.clone(), StyleDefKind::Literal(lit.clone())));
                        resolved.push((st.name.clone(), lit));
                    }
                }
            }
            StyleDefKind::Opaque => {}
        }
    }
    (resolved, parametric_locals)
}

/// One parsed field declaration header inside a `model { ... }` slice.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ModelFieldSkeleton {
    pub name: String,
    pub ty_text: Option<String>,
    pub is_empty_list_init: bool,
    pub is_legacy_list_kw: bool,
    pub is_bracket_list: bool,
    pub span: LocalSpan,
}

/// Extract shallow [`ModelFieldSkeleton`] records inside a `model { ... }` [`BodySlice`].
pub fn scan_model_field_skeletons(source: &str, model_slice: &BodySlice) -> Vec<ModelFieldSkeleton> {
    let slice_start = model_slice.span.start.min(source.len());
    let slice_end = model_slice.span.end.min(source.len());
    if slice_start >= slice_end {
        return Vec::new();
    }
    let slice = &source[slice_start..slice_end];
    let inner_rel_start = slice.find('{').map(|i| i + 1).unwrap_or(0);
    let inner_rel_end = slice.rfind('}').unwrap_or(slice.len());
    if inner_rel_start >= inner_rel_end {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut offset = slice_start + inner_rel_start;
    for raw_line in source[slice_start + inner_rel_start..slice_start + inner_rel_end].split_inclusive('\n') {
        let line_len = raw_line.len();
        let line = raw_line.trim_end_matches(['\r', '\n']);
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("var ") {
            let mut parts = rest.splitn(2, char::is_whitespace);
            if let (Some(name), Some(after)) = (parts.next(), parts.next()) {
                if is_style_ident(name) {
                    let after = after.trim_start();
                    let span = LocalSpan {
                        start: offset,
                        end: offset + line.len(),
                    };
                    if let Some(init_raw) = after.strip_prefix('=') {
                        let init_code = strip_line_comment_outside_quotes(init_raw).trim();
                        out.push(ModelFieldSkeleton {
                            name: name.to_string(),
                            ty_text: None,
                            is_empty_list_init: init_code == "[]",
                            is_legacy_list_kw: false,
                            is_bracket_list: false,
                            span,
                        });
                    } else if let Some(first) = after.chars().next() {
                        if first.is_ascii_alphabetic() || first == '[' {
                            let ty_end = after.find(char::is_whitespace).unwrap_or(after.len());
                            let ty = &after[..ty_end];
                            let tail_code = strip_line_comment_outside_quotes(&after[ty_end..]).trim();
                            let is_empty = tail_code
                                .strip_prefix('=')
                                .is_some_and(|rhs| rhs.trim() == "[]");
                            let is_legacy_list_kw = ty == "list";
                            let is_bracket_list = ty.starts_with("[]");
                            out.push(ModelFieldSkeleton {
                                name: name.to_string(),
                                ty_text: Some(ty.to_string()),
                                is_empty_list_init: is_empty,
                                is_legacy_list_kw,
                                is_bracket_list,
                                span,
                            });
                        }
                    }
                }
            }
        }
        offset += line_len;
    }
    out
}

/// Return the sole [`StoreSkeleton`] of a module iff it has `model { ... }` and zero widgets/nodes.
pub fn extract_pure_store_skeleton(tree: &ModuleItemTree) -> Option<&StoreSkeleton> {
    let mut stores = tree.items.iter().filter_map(|item| match item {
        TopItemSkeleton::Store(s) => Some(s),
        _ => None,
    });
    let has_component = tree
        .items
        .iter()
        .any(|item| matches!(item, TopItemSkeleton::Component(_)));
    if has_component {
        return None;
    }
    let store = stores.next()?;
    if stores.next().is_some() || store.model.is_none() {
        return None;
    }
    Some(store)
}

/// Per-module Tier A diagnostic summary of which legacy `ace_source_prep` rewrites still apply.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct ModulePrepAudit {
    pub is_pure_store: bool,
    pub has_widget_or_node: bool,
    pub style_decl_count: usize,
    pub style_alias_or_call_count: usize,
    pub untyped_empty_list_fields: Vec<String>,
    pub legacy_list_kw_fields: Vec<String>,
    pub bracket_list_fields: Vec<String>,
    pub fn_empty_list_locals: Vec<(String, LocalSpan)>,
    pub has_legacy_list_local: bool,
    pub has_list_str_spelling: bool,
    pub has_bare_button_label: bool,
    pub has_view_plain_interp: bool,
    pub has_vm_native_calls: bool,
    pub has_storage_calls: bool,
    pub has_view_fns: bool,
    pub has_store_handler_control_flow: bool,
    pub has_useweb: bool,
}

impl ModulePrepAudit {
    /// Returns `true` when the module uses clean modern `.at` syntax and needs zero cross-body or legacy rewrites.
    pub fn is_native_clean(&self) -> bool {
        self.style_alias_or_call_count == 0
            && self.untyped_empty_list_fields.is_empty()
            && self.legacy_list_kw_fields.is_empty()
            && self.bracket_list_fields.is_empty()
            && self.fn_empty_list_locals.is_empty()
            && !self.has_legacy_list_local
            && !self.has_list_str_spelling
            && !self.has_bare_button_label
            && !self.has_view_plain_interp
            && !self.has_vm_native_calls
            && !self.has_storage_calls
            && !self.has_view_fns
            && !self.has_store_handler_control_flow
            && !self.has_useweb
    }
}

fn contains_token_outside_comments_and_strings(src: &str, needles: &[&str]) -> bool {
    let bytes = src.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'/' && bytes.get(i + 1) == Some(&b'/') {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b'/' && bytes.get(i + 1) == Some(&b'*') {
            if let Some(end) = src[i + 2..].find("*/") {
                i = i + 2 + end + 2;
            } else {
                break;
            }
            continue;
        }
        if b == b'"' || b == b'`' {
            let q = b;
            i += 1;
            let mut esc = false;
            while i < bytes.len() {
                let c = bytes[i];
                i += 1;
                if esc {
                    esc = false;
                } else if c == b'\\' {
                    esc = true;
                } else if c == q {
                    break;
                }
            }
            continue;
        }
        let rest = &src[i..];
        for needle in needles {
            if rest.starts_with(needle) {
                return true;
            }
        }
        i += src[i..].chars().next().map(char::len_utf8).unwrap_or(1);
    }
    false
}

fn body_has_bare_button_label(slice: &str) -> bool {
    for line in slice.lines() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("button ") {
            if let Some(label) = rest.trim_end().strip_suffix('{').map(str::trim) {
                if is_style_ident(label) {
                    return true;
                }
            }
        }
    }
    false
}

fn body_has_plain_interp(slice: &str) -> bool {
    if !slice.contains("${") {
        return false;
    }
    let bytes = slice.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        if b == b'/' && bytes.get(i + 1) == Some(&b'/') {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b == b'/' && bytes.get(i + 1) == Some(&b'*') {
            if let Some(end) = slice[i + 2..].find("*/") {
                i = i + 2 + end + 2;
            } else {
                break;
            }
            continue;
        }
        if b == b'`' {
            i += 1;
            let mut esc = false;
            while i < bytes.len() {
                let c = bytes[i];
                i += 1;
                if esc {
                    esc = false;
                } else if c == b'\\' {
                    esc = true;
                } else if c == b'`' {
                    break;
                }
            }
            continue;
        }
        if b == b'"' {
            let prev_is_ident = i > 0
                && matches!(bytes[i - 1], b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_');
            i += 1;
            let mut esc = false;
            let mut found = false;
            while i < bytes.len() {
                let c = bytes[i];
                if esc {
                    esc = false;
                    i += 1;
                    continue;
                }
                if c == b'\\' {
                    esc = true;
                    i += 1;
                    continue;
                }
                if c == b'"' {
                    i += 1;
                    break;
                }
                if c == b'$' && bytes.get(i + 1) == Some(&b'{') && !prev_is_ident {
                    found = true;
                }
                i += 1;
            }
            if found {
                return true;
            }
            continue;
        }
        i += 1;
    }
    false
}

fn scan_untyped_empty_list_locals_in_slice(
    source: &str,
    slice: &BodySlice,
    out: &mut Vec<(String, LocalSpan)>,
    has_legacy_list_local: &mut bool,
) {
    let start = slice.span.start.min(source.len());
    let end = slice.span.end.min(source.len());
    if start >= end {
        return;
    }
    let mut offset = start;
    for raw_line in source[start..end].split_inclusive('\n') {
        let len = raw_line.len();
        let line = raw_line.trim_end_matches(['\r', '\n']);
        let trimmed = line.trim_start();
        if !trimmed.starts_with("//") {
            if let Some(decl) = trimmed.strip_prefix("var ").or_else(|| trimmed.strip_prefix("let ")) {
                if let Some((name, val)) = decl.split_once('=') {
                    let name_t = name.trim();
                    let val_code = strip_line_comment_outside_quotes(val).trim();
                    if is_style_ident(name_t) && val_code == "[]" {
                        out.push((
                            name_t.to_string(),
                            LocalSpan {
                                start: offset,
                                end: offset + line.len(),
                            },
                        ));
                    } else if val_code == "[]" {
                        let mut parts = name_t.split_whitespace();
                        if let (Some(ident), Some(ty)) = (parts.next(), parts.next()) {
                            if is_style_ident(ident) && ty == "list" && parts.next().is_none() {
                                *has_legacy_list_local = true;
                            }
                        }
                    }
                }
            }
        }
        offset += len;
    }
}

/// Audit a module's Tier A skeleton and sliced declarations to classify which legacy `ace_source_prep`
/// passes still apply vs whether the module is already native-clean.
pub fn audit_module_prep(source: &str, tree: &ModuleItemTree) -> ModulePrepAudit {
    let mut audit = ModulePrepAudit::default();
    let pure_store = extract_pure_store_skeleton(tree);
    audit.is_pure_store = pure_store.is_some();

    for item in &tree.items {
        match item {
            TopItemSkeleton::Style(st) => {
                audit.style_decl_count += 1;
                if matches!(st.def, StyleDefKind::Alias(_) | StyleDefKind::Call { .. }) {
                    audit.style_alias_or_call_count += 1;
                }
            }
            TopItemSkeleton::Fn(f) => {
                if let Some(body) = &f.body {
                    scan_untyped_empty_list_locals_in_slice(
                        source,
                        body,
                        &mut audit.fn_empty_list_locals,
                        &mut audit.has_legacy_list_local,
                    );
                }
            }
            TopItemSkeleton::Store(s) => {
                if let Some(model) = &s.model {
                    for f in scan_model_field_skeletons(source, model) {
                        if f.ty_text.is_none() && f.is_empty_list_init {
                            audit.untyped_empty_list_fields.push(f.name.clone());
                        }
                        if f.is_legacy_list_kw {
                            audit.legacy_list_kw_fields.push(f.name.clone());
                        }
                        if f.is_bracket_list {
                            audit.bracket_list_fields.push(f.name.clone());
                        }
                    }
                }
                for h in &s.handlers {
                    let body = h.body.span.slice(source);
                    if !audit.has_legacy_list_local
                        && contains_token_outside_comments_and_strings(body, &["list = []"])
                    {
                        audit.has_legacy_list_local = true;
                    }
                    if !audit.has_store_handler_control_flow
                        && contains_token_outside_comments_and_strings(
                            body,
                            &["return", "break", "continue", ".pop("],
                        )
                    {
                        audit.has_store_handler_control_flow = true;
                    }
                }
                for helper in &s.helpers {
                    if let Some(body) = &helper.body {
                        scan_untyped_empty_list_locals_in_slice(
                            source,
                            body,
                            &mut audit.fn_empty_list_locals,
                            &mut audit.has_legacy_list_local,
                        );
                    }
                }
            }
            TopItemSkeleton::Component(c) => {
                audit.has_widget_or_node = true;
                if let Some(model) = &c.model {
                    for f in scan_model_field_skeletons(source, model) {
                        if f.ty_text.is_none() && f.is_empty_list_init {
                            audit.untyped_empty_list_fields.push(f.name.clone());
                        }
                        if f.is_legacy_list_kw {
                            audit.legacy_list_kw_fields.push(f.name.clone());
                        }
                        if f.is_bracket_list {
                            audit.bracket_list_fields.push(f.name.clone());
                        }
                    }
                }
                for v in c.view.iter().chain(c.named_views.iter().map(|(_, b)| b)) {
                    let slice = v.span.slice(source);
                    if !audit.has_bare_button_label && body_has_bare_button_label(slice) {
                        audit.has_bare_button_label = true;
                    }
                    if !audit.has_view_plain_interp && body_has_plain_interp(slice) {
                        audit.has_view_plain_interp = true;
                    }
                }
            }
            _ => {}
        }
    }

    audit.has_list_str_spelling =
        source.contains("List<str>") && contains_token_outside_comments_and_strings(source, &["List<str>"]);
    audit.has_vm_native_calls = (source.contains("dialog_open(")
        || source.contains("dialog_save(")
        || source.contains("file_basename("))
        && contains_token_outside_comments_and_strings(
            source,
            &["dialog_open(", "dialog_save(", "file_basename("],
        );
    audit.has_storage_calls = (source.contains("storage.") || source.contains("Time.now_sec("))
        && contains_token_outside_comments_and_strings(
            source,
            &["storage.get(", "storage.set(", "Time.now_sec("],
        );
    audit.has_view_fns =
        source.contains("view fn ") && contains_token_outside_comments_and_strings(source, &["view fn "]);
    audit.has_useweb = (source.contains("use.web") || source.contains(".vue\""))
        && (contains_token_outside_comments_and_strings(source, &["use.web"])
            || source.lines().any(|l| !l.trim_start().starts_with("//") && l.contains(".vue\"")));
    audit
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;
    use std::time::Instant;

    #[test]
    fn lazy_widget_keeps_forwarded_handlers_and_named_store_calls() {
        let widget = r#"use data: DataStore
widget App {
    msg { Open, Refresh, Report, Unused }
    on {
        .Open -> { .Refresh() }
        .Refresh -> { DataStore.Load() }
        .Unused -> { .Report() }
    }
}"#;
        let store = r#"store DataStore {
    on {
        .Load -> { .Count() }
        .Count -> { }
    }
}"#;
        let sources = BTreeMap::from([("app::app".into(), widget), ("app::data".into(), store)]);
        let trees = sources
            .iter()
            .map(|(k, s): (&String, &&str)| (k.clone(), scan_module_item_tree(k, s).unwrap()))
            .collect();
        let (kept, _) = compute_handler_store_closure(
            &trees,
            &sources,
            "app::app",
            "App",
            &BTreeSet::from(["Open".into()]),
        );
        assert_eq!(
            kept["app::app"],
            BTreeSet::from(["Open".into(), "Refresh".into()])
        );
        assert_eq!(
            kept["app::data"],
            BTreeSet::from(["Load".into(), "Count".into()])
        );
        let mut input = crate::source::packages::PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "app".into(),
            source: format!("use back.api: list\n{widget}"),
            provider: None,
        };
        let hints = scan_package_lazy_hints(std::slice::from_ref(&input));
        assert!(hints.component_queues[&("app::app".into(), "App".into())].0);
        assert!(!hints.uses_http);
        input.source = widget.replace("DataStore.Load()", "Http.get_json(\"/data\")");
        let hints = scan_package_lazy_hints(&[input]);
        assert!(hints.uses_http);
    }

    #[test]
    fn scans_top_level_decls_and_skips_bodies_with_strings_fstrings_and_comments() {
        let src = r#"
use math.vec: Vec2, dot
pub use types.common

const MAX_ITEMS int = 64
var global_flag bool = false
style title_style = "text-lg font-bold"

pub fn compute(a int, b str) str {
    // Comment with misleading braces: fn fake() { }
    /* Block comment with } and "{" */
    let raw = "} not closing { body"
    let ch = '}'
    let interp = f"val=${helper({k: 1, s: f"nested=${a}"})}"
    return interp
}

pub type Point {
    x int
    y int
    fn norm() int { return x + y }
}

enum Color {
    Red
    Green
}

spec Printable {
    fn show() str
}

ext Point for Printable {
    fn show() str { return "pt" }
}
"#;
        let tree = scan_module_item_tree("app.demo", src).expect("scan succeeds");
        assert!(tree.diagnostics.is_empty(), "diags: {:?}", tree.diagnostics);
        assert_eq!(tree.uses.len(), 2);
        assert_eq!(tree.uses[0].module_path, vec!["math", "vec"]);
        assert_eq!(tree.uses[0].symbols, vec!["Vec2", "dot"]);
        assert!(tree.uses[1].is_pub);

        let bodies = tree.body_hashes();
        assert!(bodies.contains_key("fn:compute"));
        assert!(bodies.contains_key("type:Point"));
        assert!(bodies.contains_key("type:Point.fn:norm"));
        assert!(bodies.contains_key("ext:Point.fn:show"));

        let compute_body = tree
            .items
            .iter()
            .find_map(|it| match it {
                TopItemSkeleton::Fn(f) if f.name == "compute" => f.body,
                _ => None,
            })
            .unwrap();
        let text = compute_body.span.slice(src);
        assert!(text.starts_with('{') && text.ends_with('}'));
        assert!(text.contains("interp"));
    }

    #[test]
    fn scans_store_and_widget_handlers_block_and_single_line() {
        let src = r#"
store CounterStore {
    model {
        var count int = 0
        var label str = f"{${1 + 2}}"
    }
    msg { Inc, Dec, Reset }
    fn helper(x int) int { return x + 1 }
    on {
        .Inc -> {
            .count += helper(1)
        }
        .Dec(step) -> {
            .count -= step
        }
        .Reset -> .count = 0
    }
}

widget App {
    use { package: official from "./components" }
    model { var active bool = true }
    view { text "hello" {} }
    view sidebar { col { text "side" {} } }
    on {
        .Init -> { store.Load() }
        .Ping -> store.Ping()
    }
}
"#;
        let tree = scan_module_item_tree("app", src).expect("scan");
        assert!(tree.diagnostics.is_empty(), "diags: {:?}", tree.diagnostics);

        let st = tree.store("CounterStore").expect("CounterStore");
        assert!(st.model.is_some());
        assert!(st.msg.is_some());
        assert_eq!(st.helpers.len(), 1);
        assert_eq!(st.helpers[0].name, "helper");
        assert_eq!(st.handlers.len(), 3);
        assert_eq!(st.handlers[0].message, "Inc");
        assert!(st.handlers[0].has_braces);
        assert_eq!(st.handlers[1].message, "Dec");
        assert_eq!(st.handlers[1].params_text, "(step)");
        assert_eq!(st.handlers[2].message, "Reset");
        assert!(!st.handlers[2].has_braces);
        assert_eq!(st.handlers[2].body.span.slice(src), ".count = 0");

        let app = tree.component("App").expect("App");
        assert_eq!(app.kind, ComponentKind::Widget);
        assert!(app.model.is_some());
        assert!(app.view.is_some());
        assert_eq!(app.named_views.len(), 1);
        assert_eq!(app.named_views[0].0, "sidebar");
        assert_eq!(app.handlers.len(), 2);
        assert_eq!(app.handlers[0].message, "Init");
        assert_eq!(app.handlers[1].message, "Ping");
        assert!(!app.handlers[1].has_braces);
    }

    #[test]
    fn stub_untouched_handlers_replaces_only_unselected_and_preserves_line_count() {
        let src = r#"store AppStore {
    model { var n int = 0 }
    msg { Init, ColdA, ColdB }
    on {
        .Init -> {
            .n = 1
        }
        .ColdA -> {
            let x = 10
            .n = x
        }
        .ColdB -> { .n = 2 }
    }
}"#;
        let tree = scan_module_item_tree("store", src).unwrap();
        let keep = BTreeSet::from(["Init"]);
        let stubbed = stub_untouched_handlers(src, &tree, &keep);

        assert_eq!(
            stubbed.bytes().filter(|&b| b == b'\n').count(),
            src.bytes().filter(|&b| b == b'\n').count()
        );
        assert!(stubbed.contains(".n = 1"));
        assert!(!stubbed.contains("let x = 10"));
        assert!(!stubbed.contains(".n = 2"));
    }

    #[test]
    fn handler_stubs_keep_assignment_that_infers_store_payload() {
        use crate::source::cst::FrontBudget;
        use crate::source::packages::{
            project_age_package_unit_skeleton, PackageModuleInput, PACKAGES_CAPABILITY,
        };

        let src = r#"store NotesStore {
    model {
        var draft_body str = ""
    }
    msg { Reset, Declared(str) }
    on {
        .FpEditDraft(v) -> {
            .draft_body = v
        }
        .Declared(value) -> {
            .draft_body = value
        }
        .Typed(text str) -> {
            .draft_body = text
        }
        .Reset -> {
            .draft_body = ""
        }
    }
}"#;
        let tree = scan_module_item_tree("app::notes_store", src).unwrap();
        let stubbed = stub_untouched_handlers(src, &tree, &BTreeSet::new());
        assert!(stubbed.contains(".draft_body = v\n"));
        assert!(!stubbed.contains(".draft_body = value"));
        assert!(!stubbed.contains(".draft_body = text"));
        assert!(!stubbed.contains(".draft_body = \"\""));

        let units = vec![PackageModuleInput {
            package: "app".into(),
            version: "1.0.0".into(),
            id: "notes_store".into(),
            source: stubbed,
            provider: None,
        }];
        let app = r#"use notes_store: NotesStore
widget App {
    view { text NotesStore.draft_body {} }
}"#;
        let checked = project_age_package_unit_skeleton(
            app,
            "app",
            &units,
            &[PACKAGES_CAPABILITY.to_string()],
            FrontBudget::WORK_OWNED_64MIB,
        )
        .expect("route discovery should bind the inferred store payload");
        assert!(checked.age_components[0]
            .0
            .messages
            .iter()
            .any(|msg| msg.name == "St_FpEditDraft" && msg.payload.as_slice() == ["str"]));
    }

    #[test]
    fn incremental_index_scans_only_demanded_modules() {
        let mut idx = IncrementalPackageIndex::new();
        idx.register_source(
            "app",
            "use math: add\nfn main() int { return add(1, 2) }\n",
        );
        idx.register_source("math", "pub fn add(a int, b int) int { return a + b }\n");
        idx.register_source("unused_a", "fn heavy_a() int { return 1 }\n");
        idx.register_source("unused_b", "fn heavy_b() int { return 2 }\n");
        idx.register_source("unused_c", "fn heavy_c() int { return 3 }\n");

        assert!(idx.scanned_modules().is_empty());

        let found = idx.resolve_symbol("app", "add").unwrap();
        assert!(found.is_some());
        assert_eq!(found.unwrap().module_id, "math");
        assert_eq!(idx.scanned_modules(), vec!["app".to_string(), "math".to_string()]);
    }

    #[test]
    fn order_independent_exports_and_ext_resolution() {
        let m1 = "pub type Item { v int }\n";
        let m2 = "ext Item { fn score() int { return 10 } }\n";

        let mut idx1 = IncrementalPackageIndex::new();
        idx1.register_source("m1", m1);
        idx1.register_source("m2", m2);
        let e1a = idx1.exports_of("m1").unwrap();
        let r1 = idx1.resolve_ext_method("Item", "score", &["m1", "m2"]).unwrap();

        let mut idx2 = IncrementalPackageIndex::new();
        idx2.register_source("m2", m2);
        idx2.register_source("m1", m1);
        let r2 = idx2.resolve_ext_method("Item", "score", &["m2", "m1"]).unwrap();
        let e2a = idx2.exports_of("m1").unwrap();

        assert_eq!(e1a, e2a);
        assert_eq!(r1.as_ref().map(|(m, f)| (m, &f.name)), r2.as_ref().map(|(m, f)| (m, &f.name)));
        assert_eq!(idx1.scanned_modules(), idx2.scanned_modules());
    }

    #[test]
    fn duplicate_top_level_decl_reports_redefinition_diagnostic() {
        let src = r#"
fn dup() int { return 1 }
fn dup() int { return 2 }
type Foo { x int }
type Foo { y int }
"#;
        let tree = scan_module_item_tree("dup_mod", src).unwrap();
        assert_eq!(tree.diagnostics.len(), 2);
        assert!(tree
            .diagnostics
            .iter()
            .all(|d| d.code == "source.redefinition"));
    }

    #[test]
    fn update_source_tracks_body_only_diffs_and_invalidates_negative_deps() {
        let mut idx = IncrementalPackageIndex::new();
        idx.register_source(
            "app",
            r#"
use helper: missing_fn
fn main() int { return 1 }
"#,
        );
        idx.register_source("helper", "pub fn present() int { return 1 }\n");

        // Trigger missing symbol + missing ext negative dependencies.
        assert!(idx.resolve_symbol("app", "missing_fn").unwrap().is_none());
        assert!(idx
            .resolve_ext_method("Str", "trim_extra", &["helper"])
            .unwrap()
            .is_none());
        assert!(idx.negative_deps().contains(&NegativeDep::MissingSymbol {
            from_module: "app".into(),
            name: "missing_fn".into(),
        }));
        assert!(idx.negative_deps().contains(&NegativeDep::MissingExtMethod {
            target_type: "Str".into(),
            method: "trim_extra".into(),
        }));

        // Body-only edit to `app::main`: exports stay untouched, only `fn:main` body diffs.
        let diff1 = idx
            .update_source(
                "app",
                r#"
use helper: missing_fn
fn main() int { return 999 }
"#,
            )
            .unwrap();
        assert!(!diff1.exports_changed);
        assert_eq!(diff1.changed_bodies, vec!["fn:main".to_string()]);
        assert!(diff1.invalidated_negative_deps.is_empty());

        // Adding `missing_fn` + `ext Str { fn trim_extra ... }` invalidates both negative deps!
        let diff2 = idx
            .update_source(
                "helper",
                r#"
pub fn present() int { return 1 }
pub fn missing_fn() int { return 7 }
ext Str { fn trim_extra() int { return 0 } }
"#,
            )
            .unwrap();
        assert!(diff2.exports_changed);
        assert_eq!(diff2.invalidated_negative_deps.len(), 2);
        assert!(idx.negative_deps().is_empty());
    }

    #[test]
    fn real_auto_edit_corpus_scans_fast_and_extracts_all_handlers() {
        let front = Path::new(r"D:\autostack\auto-edit\specs\auto-edit\src\front");
        let store_path = front.join("editor_store.at");
        let app_path = front.join("app.at");
        if !store_path.is_file() || !app_path.is_file() {
            return;
        }
        let store_src = std::fs::read_to_string(&store_path).unwrap();
        let app_src = std::fs::read_to_string(&app_path).unwrap();

        let t0 = Instant::now();
        let store_tree = scan_module_item_tree("app::editor_store", &store_src).unwrap();
        let app_tree = scan_module_item_tree("app::app", &app_src).unwrap();
        let elapsed_ms = t0.elapsed().as_millis();

        assert!(
            store_tree.diagnostics.is_empty(),
            "editor_store diags: {:?}",
            store_tree.diagnostics
        );
        assert!(
            app_tree.diagnostics.is_empty(),
            "app diags: {:?}",
            app_tree.diagnostics
        );

        let editor_store = store_tree.store("EditorStore").expect("EditorStore found");
        assert!(editor_store.model.is_some());
        assert!(editor_store.msg.is_some());
        assert!(
            editor_store.handlers.len() >= 100,
            "expected >= 100 handlers in EditorStore, found {}",
            editor_store.handlers.len()
        );

        let app_widget = app_tree.component("App").expect("App widget found");
        assert!(app_widget.view.is_some());
        assert!(
            app_widget.handlers.len() >= 50,
            "expected >= 50 handlers in App, found {}",
            app_widget.handlers.len()
        );
        assert!(
            elapsed_ms < 100,
            "Tier A scan of auto-edit should be < 100ms, took {elapsed_ms}ms"
        );
    }

    #[test]
    fn sp3c_style_def_kind_parses_and_resolves_local_and_dep_styles() {
        let src = r#"
pub style base = "px-2 py-1" // comment
style alias_base = base
style badge(bg: str = "bg-blue-500", text str = "text-white") = "rounded {bg} {text}"
style chip(cls str = "hover:bg-blue-500") = "px-2 {cls}"
style info_badge = badge("bg-sky-500")
style hover_pos_badge = badge("hover:bg-blue-500")
style hover_named_badge = badge(bg: "hover:bg-sky-500")
style chip_default = chip()
style card = dep_recipe(size: "xl")
"#;
        let tree = scan_module_item_tree("app::styles", src).unwrap();
        let mut deps = BTreeMap::new();
        let (_, dep_def) =
            parse_style_def_decl(r#"pub style dep_recipe(size: str = "md") = "p-4 text-{size}""#)
                .unwrap();
        deps.insert("dep_recipe".to_string(), dep_def);

        let (resolved, parametric) = resolve_local_styles_from_tree(&tree, &deps);
        assert_eq!(parametric, vec!["badge".to_string(), "chip".to_string()]);
        assert_eq!(
            resolved,
            vec![
                ("base".to_string(), "\"px-2 py-1\"".to_string()),
                ("alias_base".to_string(), "\"px-2 py-1\"".to_string()),
                (
                    "info_badge".to_string(),
                    "\"rounded bg-sky-500 text-white\"".to_string()
                ),
                (
                    "hover_pos_badge".to_string(),
                    "\"rounded hover:bg-blue-500 text-white\"".to_string()
                ),
                (
                    "hover_named_badge".to_string(),
                    "\"rounded hover:bg-sky-500 text-white\"".to_string()
                ),
                (
                    "chip_default".to_string(),
                    "\"px-2 hover:bg-blue-500\"".to_string()
                ),
                ("card".to_string(), "\"p-4 text-xl\"".to_string()),
            ]
        );
    }

    #[test]
    fn sp3c_audit_module_prep_distinguishes_clean_vs_legacy_modules() {
        let clean = r#"
style card = "rounded p-2"
widget App {
    model {
        var items List<Str> = []
        var count int = 0
    }
    view {
        text f"Count: ${.count}" { style: card }
    }
}
fn helper() List<Str> {
    var xs List<Str> = []
    return xs
}
"#;
        let clean_tree = scan_module_item_tree("app::clean", clean).unwrap();
        let clean_audit = audit_module_prep(clean, &clean_tree);
        assert!(clean_audit.is_native_clean(), "{clean_audit:?}");
        assert!(!clean_audit.is_pure_store);
        assert!(clean_audit.has_widget_or_node);

        let legacy_store = r#"
store LegacyStore {
    model {
        var rows = []
        var legacy list = []
        var tags []str = []
    }
    on {
        .Load -> {
            var p Str = file_basename("/a/b.txt")
            if p == "" { return }
        }
    }
}
"#;
        let store_tree = scan_module_item_tree("app::legacy", legacy_store).unwrap();
        let store_audit = audit_module_prep(legacy_store, &store_tree);
        assert!(store_audit.is_pure_store);
        assert!(extract_pure_store_skeleton(&store_tree).is_some());
        assert!(!store_audit.is_native_clean());
        assert_eq!(store_audit.untyped_empty_list_fields, vec!["rows".to_string()]);
        assert_eq!(store_audit.legacy_list_kw_fields, vec!["legacy".to_string()]);
        assert_eq!(store_audit.bracket_list_fields, vec!["tags".to_string()]);
        assert!(store_audit.has_vm_native_calls);
        assert!(store_audit.has_store_handler_control_flow);

        let mixed = r#"
store S { model { var x int = 0 } }
widget W { view { text "ok" {} } }
"#;
        let mixed_tree = scan_module_item_tree("app::mixed", mixed).unwrap();
        assert!(extract_pure_store_skeleton(&mixed_tree).is_none());
    }
}
