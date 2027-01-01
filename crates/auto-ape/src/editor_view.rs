use crate::store::valid_key;
use crate::ui::contains_unsafe_markup;
use crate::{validate_tokens, word_char, Category, Error, Payload, Token, MAX_TOKENS};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const SYNTAX_V2_POINT: &str = "editor.syntax/v2";
pub const FOLDING_POINT: &str = "editor.folding/v1";
pub const DECORATION_POINT: &str = "editor.decoration/v1";

pub const MAX_VIEWPORT_BYTES: usize = 128 * 1024;
pub const MAX_VIEWPORT_LINES: usize = 512;
pub const MAX_CARRY_STATE_BYTES: usize = 1024;
pub const MAX_VIEW_RULES_BYTES: usize = 16 * 1024;
pub const MAX_VIEW_RULE_ENTRIES: usize = 64;
pub const MAX_FOLDING_RANGES: usize = 2048;
pub const MAX_FOLD_COLLAPSED_TEXT_BYTES: usize = 64;
pub const MAX_DECORATIONS: usize = 512;
pub const MAX_DECORATION_TEXT_BYTES: usize = 128;
pub const MAX_DECORATION_HOVER_BYTES: usize = 512;

#[cfg(feature = "av")]
fn view_av_limits() -> ace_av_core::av::ExecLimits {
    ace_av_core::av::ExecLimits {
        max_steps: 250_000,
        max_frames: 32,
        max_slot_bytes: 1024 * 1024,
        max_trace_bytes: 0,
        wall: std::time::Duration::from_millis(50),
        ..ace_av_core::av::ExecLimits::default()
    }
}

pub fn validate_editor_view_permissions(
    point: &str,
    payload: Payload,
    permissions: &[String],
) -> Result<(), Error> {
    if point != SYNTAX_V2_POINT && point != FOLDING_POINT && point != DECORATION_POINT {
        return Ok(());
    }
    match payload {
        Payload::Abc => {
            if !permissions.iter().any(|p| p == "code.abc") {
                return Err(Error::Permission(format!(
                    "{point} abc payload requires code.abc permission"
                )));
            }
            Ok(())
        }
        Payload::Resource | Payload::Source => Ok(()),
        Payload::TreesitterQuery | Payload::NativeCdylib => Err(Error::Compatibility(format!(
            "{point} does not support {payload:?} payload"
        ))),
    }
}

fn has_control_chars(s: &str) -> bool {
    s.bytes().any(|b| b < 0x20 || b == 0x7f)
}

fn split_lines_lossless(text: &str) -> Vec<&str> {
    if text.is_empty() {
        return Vec::new();
    }
    text.split('\n')
        .map(|l| l.strip_suffix('\r').unwrap_or(l))
        .collect()
}

// ── editor.syntax/v2 ────────────────────────────────────────────────────────

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ViewportSyntaxRequest {
    pub document_revision: u64,
    pub language: String,
    pub start_line: usize,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub carry_state: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ViewportSyntaxResponse {
    pub document_revision: u64,
    pub start_line: usize,
    #[serde(default)]
    pub tokens: Vec<Token>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_state: Option<String>,
}

// `Token` already implements `Serialize`; for `ViewportSyntaxResponse` deserialization
// we deserialize tokens via a local helper struct matching `Token` fields.
impl<'de> Deserialize<'de> for Token {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct RawToken {
            start: usize,
            end: usize,
            category: Category,
        }
        let raw = RawToken::deserialize(deserializer)?;
        Ok(Token {
            start: raw.start,
            end: raw.end,
            category: raw.category,
        })
    }
}

pub fn validate_viewport_syntax_request(req: &ViewportSyntaxRequest) -> Result<(), Error> {
    if req.text.len() > MAX_VIEWPORT_BYTES {
        return Err(Error::Budget("viewport bytes"));
    }
    let line_count = split_lines_lossless(&req.text).len();
    if line_count > MAX_VIEWPORT_LINES {
        return Err(Error::Budget("viewport lines"));
    }
    if let Some(state) = &req.carry_state {
        if state.len() > MAX_CARRY_STATE_BYTES {
            return Err(Error::Budget("carry_state bytes"));
        }
    }
    Ok(())
}

pub fn validate_viewport_syntax_response(
    req: &ViewportSyntaxRequest,
    resp: &ViewportSyntaxResponse,
) -> Result<(), Error> {
    if resp.document_revision != req.document_revision {
        return Err(Error::Conflict(format!(
            "stale viewport syntax revision {} != {}",
            resp.document_revision, req.document_revision
        )));
    }
    if resp.start_line != req.start_line {
        return Err(Error::Result);
    }
    validate_tokens(&req.text, &resp.tokens)?;
    if let Some(next) = &resp.next_state {
        if next.len() > MAX_CARRY_STATE_BYTES {
            return Err(Error::Budget("next_state bytes"));
        }
    }
    Ok(())
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ViewportWordRule {
    pub word: String,
    pub category: Category,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct BlockCommentRule {
    pub start: String,
    pub end: String,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ViewportSyntaxRulesWire {
    #[serde(default)]
    words: Vec<ViewportWordRule>,
    #[serde(default)]
    line_comments: Vec<String>,
    #[serde(default)]
    block_comment: Option<BlockCommentRule>,
    #[serde(default)]
    string_delimiters: Vec<char>,
    #[serde(default = "default_true")]
    highlight_numbers: bool,
    #[serde(default)]
    ignore_case: bool,
}

fn default_true() -> bool {
    true
}

#[derive(Clone, Debug)]
pub struct ViewportSyntaxRules {
    words: BTreeMap<String, Category>,
    line_comments: Vec<String>,
    block_comment: Option<BlockCommentRule>,
    string_delimiters: Vec<char>,
    highlight_numbers: bool,
    ignore_case: bool,
}

impl ViewportSyntaxRules {
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() > MAX_VIEW_RULES_BYTES {
            return Err(Error::Budget("viewport syntax rule bytes"));
        }
        let wire: ViewportSyntaxRulesWire =
            serde_json::from_slice(bytes).map_err(|err| Error::Resource(err.to_string()))?;
        if wire.words.len() > MAX_VIEW_RULE_ENTRIES {
            return Err(Error::Budget("viewport syntax words"));
        }
        if wire.line_comments.len() > 8 {
            return Err(Error::Budget("line comment prefixes"));
        }
        if wire.string_delimiters.len() > 4 {
            return Err(Error::Budget("string delimiters"));
        }
        let mut words = BTreeMap::new();
        for w in wire.words {
            if w.word.is_empty() || w.word.len() > 64 || !w.word.chars().all(word_char) {
                return Err(Error::Resource("invalid viewport syntax word".into()));
            }
            let key = if wire.ignore_case {
                w.word.to_ascii_lowercase()
            } else {
                w.word
            };
            if words.insert(key, w.category).is_some() {
                return Err(Error::Resource("duplicate viewport syntax word".into()));
            }
        }
        for prefix in &wire.line_comments {
            if prefix.is_empty() || prefix.len() > 16 || has_control_chars(prefix) {
                return Err(Error::Resource("invalid line comment prefix".into()));
            }
        }
        if let Some(bc) = &wire.block_comment {
            if bc.start.is_empty()
                || bc.end.is_empty()
                || bc.start.len() > 16
                || bc.end.len() > 16
                || has_control_chars(&bc.start)
                || has_control_chars(&bc.end)
            {
                return Err(Error::Resource("invalid block comment rule".into()));
            }
        }
        Ok(Self {
            words,
            line_comments: wire.line_comments,
            block_comment: wire.block_comment,
            string_delimiters: wire.string_delimiters,
            highlight_numbers: wire.highlight_numbers,
            ignore_case: wire.ignore_case,
        })
    }

    pub fn highlight_viewport(
        &self,
        req: &ViewportSyntaxRequest,
    ) -> Result<ViewportSyntaxResponse, Error> {
        validate_viewport_syntax_request(req)?;
        let text = req.text.as_str();
        let bytes = text.as_bytes();
        let mut tokens = Vec::new();
        let mut i = 0usize;
        let mut in_block_comment = req.carry_state.as_deref() == Some("block_comment");

        let push_token = |tokens: &mut Vec<Token>, start: usize, end: usize, category: Category| -> Result<(), Error> {
            if start < end {
                if tokens.len() >= MAX_TOKENS {
                    return Err(Error::Budget("tokens"));
                }
                tokens.push(Token {
                    start,
                    end,
                    category,
                });
            }
            Ok(())
        };

        while i < bytes.len() {
            if in_block_comment {
                if let Some(bc) = &self.block_comment {
                    if let Some(rel_end) = text[i..].find(&bc.end) {
                        let end = i + rel_end + bc.end.len();
                        push_token(&mut tokens, i, end, Category::Comment)?;
                        i = end;
                        in_block_comment = false;
                        continue;
                    } else {
                        push_token(&mut tokens, i, bytes.len(), Category::Comment)?;
                        break;
                    }
                } else {
                    in_block_comment = false;
                }
            }

            if let Some(bc) = &self.block_comment {
                if text[i..].starts_with(&bc.start) {
                    let search_from = i + bc.start.len();
                    if let Some(rel_end) = text[search_from..].find(&bc.end) {
                        let end = search_from + rel_end + bc.end.len();
                        push_token(&mut tokens, i, end, Category::Comment)?;
                        i = end;
                    } else {
                        push_token(&mut tokens, i, bytes.len(), Category::Comment)?;
                        in_block_comment = true;
                        i = bytes.len();
                    }
                    continue;
                }
            }

            if self
                .line_comments
                .iter()
                .any(|p| text[i..].starts_with(p.as_str()))
            {
                let end = text[i..]
                    .find('\n')
                    .map(|rel| i + rel)
                    .unwrap_or(bytes.len());
                push_token(&mut tokens, i, end, Category::Comment)?;
                i = end;
                continue;
            }

            let Some(ch) = text[i..].chars().next() else {
                break;
            };
            if self.string_delimiters.contains(&ch) {
                let quote = ch;
                let mut j = i + ch.len_utf8();
                let mut escaped = false;
                while j < bytes.len() {
                    let Some(c) = text[j..].chars().next() else {
                        break;
                    };
                    j += c.len_utf8();
                    if escaped {
                        escaped = false;
                    } else if c == '\\' {
                        escaped = true;
                    } else if c == quote || c == '\n' {
                        break;
                    }
                }
                push_token(&mut tokens, i, j, Category::String)?;
                i = j;
                continue;
            }

            if word_char(ch) {
                let mut j = i + ch.len_utf8();
                while j < bytes.len() {
                    let Some(c) = text[j..].chars().next() else {
                        break;
                    };
                    if !word_char(c) {
                        break;
                    }
                    j += c.len_utf8();
                }
                let word = &text[i..j];
                let lookup_category = if self.ignore_case {
                    self.words.get(&word.to_ascii_lowercase()).copied()
                } else {
                    self.words.get(word).copied()
                };
                if let Some(category) = lookup_category {
                    push_token(&mut tokens, i, j, category)?;
                } else if self.highlight_numbers && word.bytes().all(|b| b.is_ascii_digit()) {
                    push_token(&mut tokens, i, j, Category::Number)?;
                }
                i = j;
                continue;
            }

            i += ch.len_utf8();
        }

        let resp = ViewportSyntaxResponse {
            document_revision: req.document_revision,
            start_line: req.start_line,
            tokens,
            next_state: if in_block_comment {
                Some("block_comment".to_string())
            } else {
                None
            },
        };
        validate_viewport_syntax_response(req, &resp)?;
        Ok(resp)
    }
}

pub struct ViewportSyntaxProvider(ViewportSyntaxProviderImpl);

enum ViewportSyntaxProviderImpl {
    Resource(ViewportSyntaxRules),
    #[cfg(feature = "av")]
    Code(crate::av::TextStrCodeProvider),
}

impl ViewportSyntaxProvider {
    pub fn prepare(payload: Payload, bytes: &[u8]) -> Result<Self, Error> {
        let inner = match payload {
            Payload::Resource => {
                ViewportSyntaxProviderImpl::Resource(ViewportSyntaxRules::parse(bytes)?)
            }
            #[cfg(feature = "av")]
            Payload::Source => {
                ViewportSyntaxProviderImpl::Code(crate::av::TextStrCodeProvider::load(
                    &crate::av::compile_text_str_abc(bytes)?,
                )?)
            }
            #[cfg(feature = "av")]
            Payload::Abc => {
                ViewportSyntaxProviderImpl::Code(crate::av::TextStrCodeProvider::load(bytes)?)
            }
            #[cfg(not(feature = "av"))]
            Payload::Source | Payload::Abc => {
                return Err(Error::Compatibility("AV provider not enabled".into()));
            }
            Payload::TreesitterQuery | Payload::NativeCdylib => {
                return Err(Error::Compatibility(format!(
                    "editor.syntax/v2 does not support {payload:?}"
                )));
            }
        };
        Ok(Self(inner))
    }

    pub fn highlight_viewport_with_cancel(
        &self,
        req: &ViewportSyntaxRequest,
        cancel: &std::sync::atomic::AtomicBool,
    ) -> Result<ViewportSyntaxResponse, Error> {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        validate_viewport_syntax_request(req)?;
        match &self.0 {
            ViewportSyntaxProviderImpl::Resource(rules) => rules.highlight_viewport(req),
            #[cfg(feature = "av")]
            ViewportSyntaxProviderImpl::Code(code) => {
                let input =
                    serde_json::to_string(req).map_err(|err| Error::Resource(err.to_string()))?;
                let out = code.call_with_cancel(&input, &view_av_limits(), cancel)?;
                let resp: ViewportSyntaxResponse =
                    serde_json::from_str(&out).map_err(|_| Error::Result)?;
                validate_viewport_syntax_response(req, &resp)?;
                Ok(resp)
            }
        }
    }
}

// ── editor.folding/v1 ───────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FoldingKind {
    Region,
    Comment,
    Imports,
    Block,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FoldingRange {
    pub start_line: usize,
    pub end_line: usize,
    pub kind: FoldingKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub collapsed_text: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FoldingRequest {
    pub document_revision: u64,
    pub language: String,
    pub start_line: usize,
    pub total_lines: usize,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct FoldingResponse {
    pub document_revision: u64,
    #[serde(default)]
    pub ranges: Vec<FoldingRange>,
}

pub fn validate_folding_request(req: &FoldingRequest) -> Result<(), Error> {
    if req.text.len() > MAX_VIEWPORT_BYTES {
        return Err(Error::Budget("folding text bytes"));
    }
    Ok(())
}

pub fn validate_folding_response(
    req: &FoldingRequest,
    resp: &FoldingResponse,
) -> Result<(), Error> {
    if resp.document_revision != req.document_revision {
        return Err(Error::Conflict(format!(
            "stale folding revision {} != {}",
            resp.document_revision, req.document_revision
        )));
    }
    if resp.ranges.len() > MAX_FOLDING_RANGES {
        return Err(Error::Budget("folding ranges"));
    }
    let slice_lines = split_lines_lossless(&req.text).len();
    let max_end_exclusive = req.start_line.saturating_add(slice_lines).min(req.total_lines);
    let mut prev_start: Option<usize> = None;
    for r in &resp.ranges {
        if r.start_line >= r.end_line
            || r.start_line < req.start_line
            || r.end_line >= max_end_exclusive
            || prev_start.is_some_and(|prev| prev >= r.start_line)
        {
            return Err(Error::Result);
        }
        if let Some(collapsed) = &r.collapsed_text {
            if collapsed.len() > MAX_FOLD_COLLAPSED_TEXT_BYTES
                || has_control_chars(collapsed)
                || contains_unsafe_markup(collapsed)
            {
                return Err(Error::Result);
            }
        }
        prev_start = Some(r.start_line);
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(tag = "strategy", rename_all = "snake_case")]
pub enum FoldingRule {
    MarkerPair {
        start_prefix: String,
        end_prefix: String,
        kind: FoldingKind,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        collapsed_text: Option<String>,
    },
    DelimiterPair {
        open: String,
        close: String,
        kind: FoldingKind,
    },
    IndentBlock {
        #[serde(default = "default_indent_step")]
        min_indent_step: usize,
        #[serde(default = "default_true")]
        ignore_blank_lines: bool,
        #[serde(default)]
        comment_prefixes: Vec<String>,
        kind: FoldingKind,
    },
}

fn default_indent_step() -> usize {
    1
}

#[derive(Clone, Debug)]
pub struct FoldingRules(Vec<FoldingRule>);

impl FoldingRules {
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() > MAX_VIEW_RULES_BYTES {
            return Err(Error::Budget("folding rule bytes"));
        }
        let rules: Vec<FoldingRule> =
            serde_json::from_slice(bytes).map_err(|err| Error::Resource(err.to_string()))?;
        if rules.is_empty() {
            return Err(Error::Resource("empty folding rules".into()));
        }
        if rules.len() > 32 {
            return Err(Error::Budget("folding rules"));
        }
        for rule in &rules {
            match rule {
                FoldingRule::MarkerPair {
                    start_prefix,
                    end_prefix,
                    collapsed_text,
                    ..
                } => {
                    if start_prefix.is_empty()
                        || end_prefix.is_empty()
                        || start_prefix.len() > 32
                        || end_prefix.len() > 32
                        || has_control_chars(start_prefix)
                        || has_control_chars(end_prefix)
                    {
                        return Err(Error::Resource("invalid marker_pair folding rule".into()));
                    }
                    if let Some(c) = collapsed_text {
                        if c.len() > MAX_FOLD_COLLAPSED_TEXT_BYTES || has_control_chars(c) {
                            return Err(Error::Resource("invalid collapsed_text".into()));
                        }
                    }
                }
                FoldingRule::DelimiterPair { open, close, .. } => {
                    if open.is_empty()
                        || close.is_empty()
                        || open.len() > 16
                        || close.len() > 16
                        || has_control_chars(open)
                        || has_control_chars(close)
                    {
                        return Err(Error::Resource("invalid delimiter_pair folding rule".into()));
                    }
                }
                FoldingRule::IndentBlock {
                    min_indent_step,
                    comment_prefixes,
                    ..
                } => {
                    if *min_indent_step == 0 || comment_prefixes.len() > 8 {
                        return Err(Error::Resource("invalid indent_block folding rule".into()));
                    }
                }
            }
        }
        Ok(Self(rules))
    }

    pub fn fold(&self, req: &FoldingRequest) -> Result<FoldingResponse, Error> {
        validate_folding_request(req)?;
        let lines = split_lines_lossless(&req.text);
        let mut by_start: BTreeMap<usize, FoldingRange> = BTreeMap::new();

        for rule in &self.0 {
            match rule {
                FoldingRule::MarkerPair {
                    start_prefix,
                    end_prefix,
                    kind,
                    collapsed_text,
                } => {
                    let mut stack: Vec<usize> = Vec::new();
                    for (idx, line) in lines.iter().enumerate() {
                        let trimmed = line.trim_start();
                        if trimmed.starts_with(start_prefix.as_str()) {
                            stack.push(idx);
                        } else if trimmed.starts_with(end_prefix.as_str()) {
                            if let Some(opener) = stack.pop() {
                                if opener < idx {
                                    let start_line = req.start_line + opener;
                                    let end_line = req.start_line + idx;
                                    if end_line < req.total_lines {
                                        by_start.entry(start_line).or_insert(FoldingRange {
                                            start_line,
                                            end_line,
                                            kind: *kind,
                                            collapsed_text: collapsed_text.clone(),
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
                FoldingRule::DelimiterPair { open, close, kind } => {
                    let mut stack: Vec<usize> = Vec::new();
                    for (idx, line) in lines.iter().enumerate() {
                        let trimmed = line.trim();
                        let opens = trimmed.ends_with(open.as_str())
                            && !trimmed.starts_with(close.as_str());
                        let closes = trimmed.starts_with(close.as_str())
                            || (trimmed.contains(close.as_str())
                                && !trimmed.contains(open.as_str()));
                        if opens {
                            stack.push(idx);
                        } else if closes {
                            if let Some(opener) = stack.pop() {
                                if opener < idx {
                                    let start_line = req.start_line + opener;
                                    let end_line = req.start_line + idx;
                                    if end_line < req.total_lines {
                                        by_start.entry(start_line).or_insert(FoldingRange {
                                            start_line,
                                            end_line,
                                            kind: *kind,
                                            collapsed_text: None,
                                        });
                                    }
                                }
                            }
                        }
                    }
                }
                FoldingRule::IndentBlock {
                    min_indent_step,
                    ignore_blank_lines,
                    comment_prefixes,
                    kind,
                } => {
                    let indent_of = |l: &str| -> usize {
                        l.chars()
                            .take_while(|c| *c == ' ' || *c == '\t')
                            .map(|c| if c == '\t' { 4 } else { 1 })
                            .sum()
                    };
                    let is_ignored = |l: &str| -> bool {
                        let t = l.trim();
                        (*ignore_blank_lines && t.is_empty())
                            || comment_prefixes.iter().any(|p| t.starts_with(p.as_str()))
                    };
                    for i in 0..lines.len() {
                        if is_ignored(lines[i]) {
                            continue;
                        }
                        let base_indent = indent_of(lines[i]);
                        let mut last_body: Option<usize> = None;
                        for j in (i + 1)..lines.len() {
                            if is_ignored(lines[j]) {
                                continue;
                            }
                            let cur_indent = indent_of(lines[j]);
                            if cur_indent >= base_indent + *min_indent_step {
                                last_body = Some(j);
                            } else {
                                break;
                            }
                        }
                        if let Some(end_rel) = last_body {
                            let start_line = req.start_line + i;
                            let end_line = req.start_line + end_rel;
                            if end_line < req.total_lines {
                                by_start.entry(start_line).or_insert(FoldingRange {
                                    start_line,
                                    end_line,
                                    kind: *kind,
                                    collapsed_text: None,
                                });
                            }
                        }
                    }
                }
            }
        }

        let ranges: Vec<FoldingRange> = by_start.into_values().take(MAX_FOLDING_RANGES).collect();
        let resp = FoldingResponse {
            document_revision: req.document_revision,
            ranges,
        };
        validate_folding_response(req, &resp)?;
        Ok(resp)
    }
}

pub struct FoldingProvider(FoldingProviderImpl);

enum FoldingProviderImpl {
    Resource(FoldingRules),
    #[cfg(feature = "av")]
    Code(crate::av::TextStrCodeProvider),
}

impl FoldingProvider {
    pub fn prepare(payload: Payload, bytes: &[u8]) -> Result<Self, Error> {
        let inner = match payload {
            Payload::Resource => FoldingProviderImpl::Resource(FoldingRules::parse(bytes)?),
            #[cfg(feature = "av")]
            Payload::Source => FoldingProviderImpl::Code(crate::av::TextStrCodeProvider::load(
                &crate::av::compile_text_str_abc(bytes)?,
            )?),
            #[cfg(feature = "av")]
            Payload::Abc => FoldingProviderImpl::Code(crate::av::TextStrCodeProvider::load(bytes)?),
            #[cfg(not(feature = "av"))]
            Payload::Source | Payload::Abc => {
                return Err(Error::Compatibility("AV provider not enabled".into()));
            }
            Payload::TreesitterQuery | Payload::NativeCdylib => {
                return Err(Error::Compatibility(format!(
                    "editor.folding/v1 does not support {payload:?}"
                )));
            }
        };
        Ok(Self(inner))
    }

    pub fn fold_with_cancel(
        &self,
        req: &FoldingRequest,
        cancel: &std::sync::atomic::AtomicBool,
    ) -> Result<FoldingResponse, Error> {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        validate_folding_request(req)?;
        match &self.0 {
            FoldingProviderImpl::Resource(rules) => rules.fold(req),
            #[cfg(feature = "av")]
            FoldingProviderImpl::Code(code) => {
                let input =
                    serde_json::to_string(req).map_err(|err| Error::Resource(err.to_string()))?;
                let out = code.call_with_cancel(&input, &view_av_limits(), cancel)?;
                let resp: FoldingResponse =
                    serde_json::from_str(&out).map_err(|_| Error::Result)?;
                validate_folding_response(req, &resp)?;
                Ok(resp)
            }
        }
    }
}

// ── editor.decoration/v1 ────────────────────────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DecorationKind {
    InlayHint,
    LineEnd,
    GutterBadge,
    LineHighlight,
}

impl DecorationKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::InlayHint => "inlay_hint",
            Self::LineEnd => "line_end",
            Self::GutterBadge => "gutter_badge",
            Self::LineHighlight => "line_highlight",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DecorationTone {
    Muted,
    Info,
    Added,
    Modified,
    Deleted,
    Warning,
    Error,
    Accent,
}

impl DecorationTone {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Muted => "muted",
            Self::Info => "info",
            Self::Added => "added",
            Self::Modified => "modified",
            Self::Deleted => "deleted",
            Self::Warning => "warning",
            Self::Error => "error",
            Self::Accent => "accent",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DecorationItem {
    pub line: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub col_byte: Option<usize>,
    pub kind: DecorationKind,
    pub text: String,
    pub tone: DecorationTone,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hover: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_id: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DecorationRequest {
    pub document_revision: u64,
    pub language: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_path: Option<String>,
    pub start_line: usize,
    pub end_line: usize,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DecorationResponse {
    pub document_revision: u64,
    #[serde(default)]
    pub items: Vec<DecorationItem>,
}

pub fn validate_decoration_request(req: &DecorationRequest) -> Result<(), Error> {
    if req.text.len() > MAX_VIEWPORT_BYTES {
        return Err(Error::Budget("decoration viewport bytes"));
    }
    let line_count = split_lines_lossless(&req.text).len();
    if line_count > MAX_VIEWPORT_LINES {
        return Err(Error::Budget("decoration viewport lines"));
    }
    if req.end_line < req.start_line {
        return Err(Error::Result);
    }
    Ok(())
}

pub fn validate_decoration_response(
    req: &DecorationRequest,
    resp: &DecorationResponse,
) -> Result<(), Error> {
    if resp.document_revision != req.document_revision {
        return Err(Error::Conflict(format!(
            "stale decoration revision {} != {}",
            resp.document_revision, req.document_revision
        )));
    }
    if resp.items.len() > MAX_DECORATIONS {
        return Err(Error::Budget("decorations"));
    }
    let lines = split_lines_lossless(&req.text);
    for item in &resp.items {
        if item.line < req.start_line || item.line >= req.end_line {
            return Err(Error::Result);
        }
        let rel = item.line - req.start_line;
        let line_text = lines.get(rel).copied().ok_or(Error::Result)?;
        if let Some(col) = item.col_byte {
            if col > line_text.len() || !line_text.is_char_boundary(col) {
                return Err(Error::Result);
            }
        }
        if item.text.len() > MAX_DECORATION_TEXT_BYTES
            || has_control_chars(&item.text)
            || contains_unsafe_markup(&item.text)
        {
            return Err(Error::Result);
        }
        if let Some(hover) = &item.hover {
            if hover.len() > MAX_DECORATION_HOVER_BYTES
                || has_control_chars(hover)
                || contains_unsafe_markup(hover)
            {
                return Err(Error::Result);
            }
        }
        if let Some(action_id) = &item.action_id {
            if action_id.is_empty() || action_id.len() > 64 || !valid_key(action_id) {
                return Err(Error::Result);
            }
        }
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DecorationRule {
    pub needle: String,
    #[serde(default)]
    pub match_prefix_only: bool,
    pub kind: DecorationKind,
    pub text: String,
    pub tone: DecorationTone,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hover: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub action_id: Option<String>,
}

#[derive(Clone, Debug)]
pub struct DecorationRules(Vec<DecorationRule>);

impl DecorationRules {
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() > MAX_VIEW_RULES_BYTES {
            return Err(Error::Budget("decoration rule bytes"));
        }
        let rules: Vec<DecorationRule> =
            serde_json::from_slice(bytes).map_err(|err| Error::Resource(err.to_string()))?;
        if rules.is_empty() {
            return Err(Error::Resource("empty decoration rules".into()));
        }
        if rules.len() > 32 {
            return Err(Error::Budget("decoration rules"));
        }
        for r in &rules {
            if r.needle.is_empty()
                || r.needle.len() > 64
                || has_control_chars(&r.needle)
                || r.text.len() > MAX_DECORATION_TEXT_BYTES
                || has_control_chars(&r.text)
                || contains_unsafe_markup(&r.text)
            {
                return Err(Error::Resource("invalid decoration rule".into()));
            }
            if let Some(hover) = &r.hover {
                if hover.len() > MAX_DECORATION_HOVER_BYTES
                    || has_control_chars(hover)
                    || contains_unsafe_markup(hover)
                {
                    return Err(Error::Resource("invalid decoration rule hover".into()));
                }
            }
            if let Some(action_id) = &r.action_id {
                if action_id.is_empty() || action_id.len() > 64 || !valid_key(action_id) {
                    return Err(Error::Resource("invalid decoration rule action_id".into()));
                }
            }
        }
        Ok(Self(rules))
    }

    pub fn decorate(&self, req: &DecorationRequest) -> Result<DecorationResponse, Error> {
        validate_decoration_request(req)?;
        let lines = split_lines_lossless(&req.text);
        let mut items = Vec::new();
        for (rel, line_text) in lines.iter().enumerate() {
            let line = req.start_line + rel;
            if line >= req.end_line {
                break;
            }
            for rule in &self.0 {
                let matched_col = if rule.match_prefix_only {
                    if line_text.trim_start().starts_with(rule.needle.as_str()) {
                        Some(line_text.len() - line_text.trim_start().len())
                    } else {
                        None
                    }
                } else {
                    line_text.find(rule.needle.as_str())
                };
                if let Some(col) = matched_col {
                    if items.len() >= MAX_DECORATIONS {
                        return Err(Error::Budget("decorations"));
                    }
                    let col_byte = match rule.kind {
                        DecorationKind::InlayHint => Some(col + rule.needle.len()),
                        DecorationKind::LineEnd
                        | DecorationKind::GutterBadge
                        | DecorationKind::LineHighlight => None,
                    };
                    items.push(DecorationItem {
                        line,
                        col_byte,
                        kind: rule.kind,
                        text: rule.text.clone(),
                        tone: rule.tone,
                        hover: rule.hover.clone(),
                        action_id: rule.action_id.clone(),
                    });
                }
            }
        }
        let resp = DecorationResponse {
            document_revision: req.document_revision,
            items,
        };
        validate_decoration_response(req, &resp)?;
        Ok(resp)
    }
}

pub struct DecorationProvider(DecorationProviderImpl);

enum DecorationProviderImpl {
    Resource(DecorationRules),
    #[cfg(feature = "av")]
    Code(crate::av::TextStrCodeProvider),
}

impl DecorationProvider {
    pub fn prepare(payload: Payload, bytes: &[u8]) -> Result<Self, Error> {
        let inner = match payload {
            Payload::Resource => DecorationProviderImpl::Resource(DecorationRules::parse(bytes)?),
            #[cfg(feature = "av")]
            Payload::Source => DecorationProviderImpl::Code(crate::av::TextStrCodeProvider::load(
                &crate::av::compile_text_str_abc(bytes)?,
            )?),
            #[cfg(feature = "av")]
            Payload::Abc => {
                DecorationProviderImpl::Code(crate::av::TextStrCodeProvider::load(bytes)?)
            }
            #[cfg(not(feature = "av"))]
            Payload::Source | Payload::Abc => {
                return Err(Error::Compatibility("AV provider not enabled".into()));
            }
            Payload::TreesitterQuery | Payload::NativeCdylib => {
                return Err(Error::Compatibility(format!(
                    "editor.decoration/v1 does not support {payload:?}"
                )));
            }
        };
        Ok(Self(inner))
    }

    pub fn decorate_with_cancel(
        &self,
        req: &DecorationRequest,
        cancel: &std::sync::atomic::AtomicBool,
    ) -> Result<DecorationResponse, Error> {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            return Err(Error::Cancelled);
        }
        validate_decoration_request(req)?;
        match &self.0 {
            DecorationProviderImpl::Resource(rules) => rules.decorate(req),
            #[cfg(feature = "av")]
            DecorationProviderImpl::Code(code) => {
                let input =
                    serde_json::to_string(req).map_err(|err| Error::Resource(err.to_string()))?;
                let out = code.call_with_cancel(&input, &view_av_limits(), cancel)?;
                let resp: DecorationResponse =
                    serde_json::from_str(&out).map_err(|_| Error::Result)?;
                validate_decoration_response(req, &resp)?;
                Ok(resp)
            }
        }
    }
}
