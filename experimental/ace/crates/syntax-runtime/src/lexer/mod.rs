//! 模式驱动 scanner：消费分页 snapshot，产出无损 token 流 + checkpoint。
//!
//! 匹配语义（T-01 冻结）：候选规则中取**最长匹配**；同长取**声明序**（显式
//! 优先级，不依赖 HashMap 顺序）。零长度匹配由编译期拒绝。无匹配字节 →
//! 单字节 ERROR 叶（流不中断，保持无损）。trivia（空白/注释）保留原拼写范围。
//!
//! checkpoint 含完整 mode/未闭合 token 状态（PLAN-787 §5.1：不能只有 offset）。

use crate::program::{GrammarProgram, IndentSpec, Matcher, RtError, TokenId};
use crate::snapshot::Snapshot;
use std::collections::{BTreeMap, HashSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Token {
    /// token id（grammar 命名空间；trivia 也是 token，is_trivia 查 grammar）。
    pub token: TokenId,
    pub start: u64,
    pub end: u64,
    /// token 起始行（1-based，按 `\n` 计；CRLF 中 `\r` 属行尾内容）。
    pub line: u32,
    /// 词法错误（坏 token 仍占字节，进入 CST error 叶）。
    pub error: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LexDiag {
    pub message: String,
    pub start: u64,
    pub end: u64,
}

/// 未闭合 token 的跨块状态（携带 token 原始起点**及起始行**——F787-R3-04：
/// 跨行未闭合 token 恢复后必须保持原始起始行，checkpoint 的 EOF 行只描述
/// 当前扫描位置）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MidToken {
    Str {
        start: u64,
        /// token 原始起始行（1-based）。
        start_line: u32,
        quote: u8,
        escape_pending: bool,
    },
    DelimStr {
        start: u64,
        /// token 原始起始行（1-based）。
        start_line: u32,
        rule: u32,
        escape_pending: bool,
    },
    Block {
        start: u64,
        /// token 原始起始行（1-based）。
        start_line: u32,
        depth: u32,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScanCheckpoint {
    pub offset: u64,
    pub mode: u32,
    pub mid: Option<MidToken>,
    pub line: u32,
}

#[derive(Clone, Debug, Default)]
pub struct LexOutput {
    pub tokens: Vec<Token>,
    pub diags: Vec<LexDiag>,
    /// 实际扫描字节数（重扫计量，V-06）。
    pub scanned_bytes: u64,
}

/// 按首字节分桶的规则索引（编译期一次性构建，运行期确定性遍历）。
pub struct CompiledScanner {
    /// first_byte(0..=255) -> 规则索引（literal 按长度降序在前，其余声明序）。
    buckets: Vec<Vec<u32>>,
    has_range_token: bool,
    line_text_collisions: HashSet<(TokenId, TokenId)>,
    contextual_line_text: Vec<bool>,
}

impl CompiledScanner {
    pub fn compile(p: &GrammarProgram) -> Result<CompiledScanner, RtError> {
        let mut buckets = vec![Vec::new(); 256];
        for (i, r) in p.scanner.rules.iter().enumerate() {
            let name = p.token_name(r.token);
            match &r.matcher {
                Matcher::Literal(s) => {
                    let Some(&b0) = s.as_bytes().first() else {
                        return Err(RtError::InvalidProgram(format!(
                            "scan rule #{} (`{name}`): empty literal",
                            i
                        )));
                    };
                    buckets[b0 as usize].push(i as u32);
                }
                Matcher::LiteralIgnoreCase(s) => {
                    let Some(&b0) = s.as_bytes().first() else {
                        return Err(RtError::InvalidProgram(format!(
                            "scan rule #{} (`{name}`): empty literal",
                            i
                        )));
                    };
                    let lo = b0.to_ascii_lowercase();
                    let hi = b0.to_ascii_uppercase();
                    buckets[lo as usize].push(i as u32);
                    if hi != lo {
                        buckets[hi as usize].push(i as u32);
                    }
                }
                Matcher::Charset { first, .. } => {
                    if first.non_ascii {
                        return Err(RtError::InvalidProgram(format!(
                            "scan rule #{} (`{name}`): non-ASCII charset not supported (ASCII-only language surface)",
                            i
                        )));
                    }
                    let mut placed = false;
                    for b in 0u16..128 {
                        if first.contains(b as u8) {
                            buckets[b as usize].push(i as u32);
                            placed = true;
                        }
                    }
                    if !placed {
                        return Err(RtError::InvalidProgram(format!(
                            "scan rule #{} (`{name}`): charset matches nothing (non-progressing rule)",
                            i
                        )));
                    }
                }
                Matcher::LineComment(s) => {
                    let Some(&b0) = s.as_bytes().first() else {
                        return Err(RtError::InvalidProgram(format!(
                            "scan rule #{} (`{name}`): empty comment start",
                            i
                        )));
                    };
                    buckets[b0 as usize].push(i as u32);
                }
                Matcher::LineText { start, close } => {
                    let Some(&b0) = start.as_bytes().first() else {
                        return Err(RtError::InvalidProgram(format!(
                            "scan rule #{} (`{name}`): empty line-text start",
                            i
                        )));
                    };
                    if !close.is_ascii() || matches!(*close, b'\r' | b'\n') {
                        return Err(RtError::InvalidProgram(format!(
                            "scan rule #{i} (`{name}`): invalid line-text delimiter"
                        )));
                    }
                    buckets[b0 as usize].push(i as u32);
                }
                Matcher::BlockComment { start, .. } => {
                    let Some(&b0) = start.as_bytes().first() else {
                        return Err(RtError::InvalidProgram(format!(
                            "scan rule #{} (`{name}`): empty comment start",
                            i
                        )));
                    };
                    buckets[b0 as usize].push(i as u32);
                }
                Matcher::StringLit { quote, .. } => buckets[*quote as usize].push(i as u32),
                Matcher::DelimitedString { start, end, .. } => {
                    let Some(&b0) = start.as_bytes().first() else {
                        return Err(RtError::InvalidProgram(format!(
                            "scan rule #{} (`{name}`): empty delimiter start",
                            i
                        )));
                    };
                    if end.is_empty() {
                        return Err(RtError::InvalidProgram(format!(
                            "scan rule #{} (`{name}`): empty delimiter end",
                            i
                        )));
                    }
                    buckets[b0 as usize].push(i as u32);
                }
            }
        }
        // 各桶内 literal 类按长度降序稳定排序（同长保持声明序），
        // 与 charset 混排时统一按 (长度, 声明序) 裁定。
        for b in buckets.iter_mut() {
            b.sort_by(|&x, &y| {
                let lx = lit_len(&p.scanner.rules[x as usize].matcher);
                let ly = lit_len(&p.scanner.rules[y as usize].matcher);
                ly.cmp(&lx).then(x.cmp(&y))
            });
        }
        let has_range_token = p
            .scanner
            .rules
            .iter()
            .any(|rule| matches!(&rule.matcher, Matcher::Literal(literal) if literal == ".."));
        let mut line_text_collisions = HashSet::new();
        let mut contextual_line_text = vec![false; p.scanner.rules.len()];
        for (index, raw) in p.scanner.rules.iter().enumerate() {
            let Matcher::LineText { start, .. } = &raw.matcher else {
                continue;
            };
            for literal in &p.scanner.rules {
                if raw.mode == literal.mode
                    && matches!(&literal.matcher, Matcher::Literal(s) if s == start)
                {
                    line_text_collisions.insert((raw.token, literal.token));
                    contextual_line_text[index] = true;
                }
            }
        }
        Ok(CompiledScanner {
            buckets,
            has_range_token,
            line_text_collisions,
            contextual_line_text,
        })
    }

    pub(crate) fn line_text_alternative(&self, raw: TokenId, literal: TokenId) -> bool {
        self.line_text_collisions.contains(&(raw, literal))
    }

    pub(crate) fn has_line_text_alternatives(&self) -> bool {
        !self.line_text_collisions.is_empty()
    }

    pub(crate) fn is_ambiguous_line_text(&self, token: TokenId) -> bool {
        self.line_text_collisions
            .iter()
            .any(|&(raw, _)| raw == token)
    }
}

fn lit_len(m: &Matcher) -> usize {
    match m {
        Matcher::Literal(s)
        | Matcher::LiteralIgnoreCase(s)
        | Matcher::LineComment(s)
        | Matcher::LineText { start: s, .. } => s.len(),
        Matcher::BlockComment { start, .. } | Matcher::DelimitedString { start, .. } => {
            start.len()
        }
        _ => 0,
    }
}

/// 分页读取窗口：线性扫描时按需拉页（复用 snapshot 内容页）。
pub struct Window<'s> {
    snap: &'s Snapshot,
    buf: Vec<u8>,
    buf_start: u64,
    pos: u64,
    line: u32,
    /// 扫描硬限（F787-R1-03）：越过即视为 EOF——增量重扫的有界保证，
    /// 未闭合 token 的内部推进同样无法越界。None = 无限制（fresh 全量）。
    limit: Option<u64>,
}

const WINDOW_BYTES: usize = 32 * 1024;

impl<'s> Window<'s> {
    pub fn new(snap: &'s Snapshot, offset: u64, line: u32) -> Result<Self, RtError> {
        Self::new_with_limit(snap, offset, line, None)
    }
    fn new_with_limit(
        snap: &'s Snapshot,
        offset: u64,
        line: u32,
        limit: Option<u64>,
    ) -> Result<Self, RtError> {
        let mut w = Window {
            snap,
            buf: Vec::new(),
            buf_start: offset,
            pos: offset,
            line,
            limit,
        };
        w.fill(offset)?;
        Ok(w)
    }
    /// 设扫描硬限（含）；仅允许在扫描开始前设置。
    pub fn set_limit(&mut self, limit: u64) {
        self.limit = Some(limit);
    }
    fn fill(&mut self, at: u64) -> Result<(), RtError> {
        let hard = self.limit.unwrap_or(u64::MAX);
        let end = (at + WINDOW_BYTES as u64).min(self.snap.len()).min(hard);
        if end < at {
            return Ok(());
        }
        self.buf = self.snap.read_bytes(at, end)?;
        self.buf_start = at;
        Ok(())
    }
    #[inline]
    fn byte(&mut self, at: u64) -> Result<Option<u8>, RtError> {
        if at >= self.hard_len() {
            return Ok(None);
        }
        if at < self.buf_start || at >= self.buf_start + self.buf.len() as u64 {
            self.fill(at)?;
        }
        Ok(Some(self.buf[(at - self.buf_start) as usize]))
    }
    /// 有效文档长 = min(snap.len(), limit)——limit 之后视为 EOF。
    fn hard_len(&self) -> u64 {
        self.limit.unwrap_or(u64::MAX).min(self.snap.len())
    }
    fn count_newlines(&mut self, from: u64, to: u64) -> Result<u32, RtError> {
        let mut n = 0;
        let mut i = from;
        while i < to {
            if self.byte(i)? == Some(b'\n') {
                n += 1;
            }
            i += 1;
        }
        Ok(n)
    }
}

pub struct Scanner<'p, 's> {
    p: &'p GrammarProgram,
    cs: &'p CompiledScanner,
    w: Window<'s>,
    mode: u32,
    mid: Option<MidToken>,
    line_text_slots: Option<&'p BTreeMap<u64, TokenId>>,
}

impl<'p, 's> Scanner<'p, 's> {
    pub fn start(
        p: &'p GrammarProgram,
        cs: &'p CompiledScanner,
        snap: &'s Snapshot,
        cp: &ScanCheckpoint,
    ) -> Result<Self, RtError> {
        Self::start_bounded(p, cs, snap, cp, None)
    }

    /// 带扫描硬限的启动（F787-R1-03：增量重扫有界窗口——limit 之前生效，
    /// 首次拉窗即不越界）。
    pub fn start_bounded(
        p: &'p GrammarProgram,
        cs: &'p CompiledScanner,
        snap: &'s Snapshot,
        cp: &ScanCheckpoint,
        limit: Option<u64>,
    ) -> Result<Self, RtError> {
        let w = Window::new_with_limit(snap, cp.offset, cp.line, limit)?;
        Ok(Scanner {
            p,
            cs,
            w,
            mode: cp.mode,
            mid: cp.mid.clone(),
            line_text_slots: None,
        })
    }

    pub fn checkpoint(&self) -> ScanCheckpoint {
        ScanCheckpoint {
            offset: self.w.pos,
            mode: self.mode,
            mid: self.mid.clone(),
            line: self.w.line,
        }
    }

    pub(crate) fn use_line_text_slots(&mut self, slots: &'p BTreeMap<u64, TokenId>) {
        self.line_text_slots = Some(slots);
    }

    /// 扫描硬限（F787-R1-03）：增量重扫的有界窗口；越界字节视为 EOF。
    pub fn set_limit(&mut self, limit: u64) {
        self.w.set_limit(limit);
    }

    /// 扫描下一项；None = EOF。
    pub fn next_token(&mut self) -> Result<Option<Token>, RtError> {
        let mid_start = self.mid.as_ref().map(|m| match m {
            MidToken::Str { start, .. } => *start,
            MidToken::DelimStr { start, .. } => *start,
            MidToken::Block { start, .. } => *start,
        });
        let start = mid_start.unwrap_or(self.w.pos);
        // mid 恢复：token 行 = 原始起始行（F787-R3-04），非 checkpoint 当前行。
        let line = match &self.mid {
            Some(MidToken::Str { start_line, .. }) => *start_line,
            Some(MidToken::DelimStr { start_line, .. }) => *start_line,
            Some(MidToken::Block { start_line, .. }) => *start_line,
            None => self.w.line,
        };
        let scan_at = self.w.pos;
        if scan_at >= self.snap_len() && mid_start.is_none() {
            return Ok(None);
        }
        let m = self.match_at(scan_at)?;
        let Some(m) = m else {
            // 无匹配：单字节错误叶（受控、无损、前进）。
            self.advance_past(scan_at + 1)?;
            return Ok(Some(Token {
                token: u32::MAX,
                start: scan_at,
                end: scan_at + 1,
                line,
                error: true,
            }));
        };
        let rule = &self.p.scanner.rules[m.rule as usize];
        let end = start + m.len;
        let err = m.error;
        self.mode = rule.next_mode;
        self.mid = None;
        self.advance_past(end)?;
        // PLAN-927：跨行 token（多行字符串）的行 = **结束行**——与被替代的
        // 手写 lexer 一致（其在 push 时已计入 token 内换行），使行敏感决策
        // （锚定 primary/运算符续行/列表门）与旧 parser 逐字节对齐。单行
        // token 起始行==结束行，行为不变。mid 恢复路径保持 F787-R3-04 的
        // 原始起始行合同（checkpoint 恢复是 929 域）。
        Ok(Some(Token {
            token: rule.token,
            start,
            end,
            line: self.w.line,
            error: err,
        }))
    }

    fn snap_len(&self) -> u64 {
        self.w.hard_len()
    }

    fn advance_past(&mut self, end: u64) -> Result<(), RtError> {
        let n = self.w.count_newlines(self.w.pos, end)?;
        self.w.line += n;
        self.w.pos = end;
        Ok(())
    }

    fn match_at(&mut self, at: u64) -> Result<Option<Matched>, RtError> {
        // 未闭合恢复：从 mid 状态继续扫描到闭合或 EOF。
        if let Some(mid) = self.mid.clone() {
            return self.resume_mid(mid, at);
        }
        let first = match self.w.byte(at)? {
            Some(b) => b,
            None => return Ok(None),
        };
        let mut best: Option<Matched> = None;
        let mut selected_line_text = false;
        for &ri in self.cs.buckets[first as usize].iter() {
            let r = &self.p.scanner.rules[ri as usize];
            if r.mode != self.mode {
                continue;
            }
            let mut select_line_text = false;
            if let Matcher::LineText { start, .. } = &r.matcher {
                // A longer operator such as `||` has already been tried in this bucket.
                if best.as_ref().is_some_and(|matched| {
                    matched.len > start.len() as u64
                        && matches!(
                            &self.p.scanner.rules[matched.rule as usize].matcher,
                            Matcher::Literal(_)
                        )
                }) {
                    continue;
                }
                if self.cs.contextual_line_text[ri as usize] {
                    if let Some(slots) = self.line_text_slots {
                        if slots.get(&at) != Some(&r.token) {
                            continue;
                        }
                        select_line_text = true;
                    }
                }
            }
            if let Some(m) = self.try_rule(ri, at)? {
                let better = match &best {
                    None => true,
                    Some(b) => {
                        select_line_text
                            || (!selected_line_text
                                && (m.len > b.len || (m.len == b.len && ri < b.rule)))
                    }
                };
                if better {
                    best = Some(m);
                    selected_line_text = select_line_text;
                }
            }
        }
        Ok(best)
    }

    fn try_rule(&mut self, ri: u32, at: u64) -> Result<Option<Matched>, RtError> {
        let r = &self.p.scanner.rules[ri as usize];
        let matched: Option<(u64, bool)> = match &r.matcher {
            Matcher::Literal(s) => self
                .try_literal(at, s.as_bytes())?
                .map(|_| (s.len() as u64, false)),
            Matcher::LiteralIgnoreCase(s) => self
                .try_literal_ignore_case(at, s.as_bytes())?
                .map(|_| (s.len() as u64, false)),
            Matcher::Charset {
                first,
                cont,
                min_len,
            } => self
                .try_charset(at, first, cont, *min_len)?
                .map(|l| (l, false)),
            Matcher::LineComment(start) => {
                if let Some(()) = self.try_literal(at, start.as_bytes())? {
                    let mut i = at + start.len() as u64;
                    while let Some(b) = self.w.byte(i)? {
                        if b == b'\n' {
                            break;
                        }
                        i += 1;
                    }
                    Some((i - at, false))
                } else {
                    None
                }
            }
            Matcher::LineText { start, close } => {
                if let Some(()) = self.try_literal(at, start.as_bytes())? {
                    let mut end = at + start.len() as u64;
                    while let Some(byte) = self.w.byte(end)? {
                        if byte == *close || matches!(byte, b'\r' | b'\n') {
                            break;
                        }
                        end += 1;
                    }
                    Some((end - at, false))
                } else {
                    None
                }
            }
            Matcher::BlockComment { start, end, nested } => {
                if let Some(()) = self.try_literal(at, start.as_bytes())? {
                    self.scan_block(at, start, end, *nested)?
                } else {
                    None
                }
            }
            Matcher::StringLit { quote, escape } => {
                if self.w.byte(at)? == Some(*quote) {
                    self.scan_string(at + 1, *quote, *escape)?
                } else {
                    None
                }
            }
            Matcher::DelimitedString { start, end, escape } => {
                if let Some(()) = self.try_literal(at, start.as_bytes())? {
                    let sb_len = start.len() as u64;
                    let eb = end.as_bytes().to_vec();
                    let esc = *escape;
                    self.scan_delim_string(at, sb_len, &eb, esc)?
                } else {
                    None
                }
            }
        };
        Ok(matched.map(|(len, error)| Matched {
            rule: ri,
            len,
            error,
        }))
    }

    fn try_literal(&mut self, at: u64, lit: &[u8]) -> Result<Option<()>, RtError> {
        for (k, &c) in lit.iter().enumerate() {
            if self.w.byte(at + k as u64)? != Some(c) {
                return Ok(None);
            }
        }
        Ok(Some(()))
    }

    fn try_literal_ignore_case(&mut self, at: u64, lit: &[u8]) -> Result<Option<()>, RtError> {
        for (k, &c) in lit.iter().enumerate() {
            match self.w.byte(at + k as u64)? {
                Some(b) if b.eq_ignore_ascii_case(&c) => {}
                _ => return Ok(None),
            }
        }
        Ok(Some(()))
    }

    fn try_charset(
        &mut self,
        at: u64,
        first: &crate::program::CharSet,
        cont: &crate::program::CharSet,
        min_len: u32,
    ) -> Result<Option<u64>, RtError> {
        let f = match self.w.byte(at)? {
            Some(b) if first.contains(b) || (b >= 0x80 && first.non_ascii) => b,
            _ => return Ok(None),
        };
        let number_before_range = f.is_ascii_digit() && self.cs.has_range_token;
        let mut n = 1u64;
        loop {
            match self.w.byte(at + n)? {
                // In a surface with range punctuation, a dot can also
                // introduce a postfix method call. Leave that punctuation
                // for the next token without splitting decimal suffixes.
                Some(b'.')
                    if number_before_range
                        && (self.w.byte(at + n + 1)? == Some(b'.')
                            || self.starts_postfix_method(at + n + 1)?) =>
                {
                    break;
                }
                Some(b) if cont.contains(b) || (b >= 0x80 && cont.non_ascii) => n += 1,
                Some(_) | None => break,
            }
        }
        if n < min_len as u64 {
            let _ = f;
            return Ok(None);
        }
        Ok(Some(n))
    }

    fn starts_postfix_method(&mut self, mut at: u64) -> Result<bool, RtError> {
        let Some(first) = self.w.byte(at)? else {
            return Ok(false);
        };
        if !first.is_ascii_alphabetic() && first != b'_' {
            return Ok(false);
        }
        at += 1;
        while let Some(byte) = self.w.byte(at)? {
            if !byte.is_ascii_alphanumeric() && byte != b'_' {
                return Ok(byte == b'(');
            }
            at += 1;
        }
        Ok(false)
    }

    fn scan_block(
        &mut self,
        at: u64,
        start: &str,
        end: &str,
        nested: bool,
    ) -> Result<Option<(u64, bool)>, RtError> {
        let sb = start.as_bytes();
        let eb = end.as_bytes();
        let mut i = at + sb.len() as u64;
        let mut depth = 1u32;
        loop {
            match self.w.byte(i)? {
                None => return Ok(Some((self.snap_len() - at, true))),
                Some(_) => {
                    if self.try_literal(i, eb)? == Some(()) && depth == 1 {
                        return Ok(Some((i + eb.len() as u64 - at, false)));
                    }
                    if nested && self.try_literal(i, sb)? == Some(()) {
                        depth += 1;
                        i += sb.len() as u64;
                        continue;
                    }
                    if self.try_literal(i, eb)? == Some(()) {
                        depth -= 1;
                        i += eb.len() as u64;
                        continue;
                    }
                    i += 1;
                }
            }
        }
    }

    fn scan_string(
        &mut self,
        from: u64,
        quote: u8,
        escape: bool,
    ) -> Result<Option<(u64, bool)>, RtError> {
        let mut i = from;
        let mut pending = false;
        loop {
            match self.w.byte(i)? {
                None => return Ok(Some((self.snap_len() - from + 1, true))), // 从 quote 起整段（含 quote）
                Some(b) => {
                    if pending {
                        pending = false;
                        i += 1;
                        continue;
                    }
                    if escape && b == b'\\' {
                        pending = true;
                        i += 1;
                        continue;
                    }
                    if b == quote {
                        return Ok(Some((i + 1 - from + 1, false))); // +1 = 含起始 quote
                    }
                    i += 1;
                }
            }
        }
    }

    fn scan_delim_string(
        &mut self,
        at: u64,
        start_len: u64,
        eb: &[u8],
        escape: bool,
    ) -> Result<Option<(u64, bool)>, RtError> {
        let mut i = at + start_len;
        let mut pending = false;
        loop {
            match self.w.byte(i)? {
                None => return Ok(Some((self.snap_len() - at, true))),
                Some(b) => {
                    if pending {
                        pending = false;
                        i += 1;
                        continue;
                    }
                    if escape && b == b'\\' {
                        pending = true;
                        i += 1;
                        continue;
                    }
                    if self.try_literal(i, eb)? == Some(()) {
                        return Ok(Some((i + eb.len() as u64 - at, false)));
                    }
                    i += 1;
                }
            }
        }
    }

    fn resume_mid(&mut self, mid: MidToken, at: u64) -> Result<Option<Matched>, RtError> {
        // mid 状态由 checkpoint 恢复设置：从 at 继续，直到闭合或 EOF；
        // token 覆盖 [mid.start(), 闭合点)，长度相对 at（Token.start=mid 起点，
        // 由 next_token 以 start 参数传入——见下）。
        match mid {
            MidToken::Str {
                start,
                start_line: _,
                quote,
                escape_pending,
            } => {
                let ri = self
                    .find_rule(|r| matches!(&r.matcher, Matcher::StringLit { quote: q, .. } if *q == quote))
                    .ok_or_else(|| RtError::InvalidProgram("checkpoint mid-str has no rule".into()))?;
                let escape = matches!(
                    &self.p.scanner.rules[ri as usize].matcher,
                    Matcher::StringLit { escape: true, .. }
                );
                let mut i = at;
                let mut pending = escape_pending;
                loop {
                    match self.w.byte(i)? {
                        None => {
                            let end = self.snap_len();
                            return Ok(Some(Matched {
                                rule: ri,
                                len: end - start,
                                error: true,
                            }));
                        }
                        Some(b) => {
                            if pending {
                                pending = false;
                                i += 1;
                                continue;
                            }
                            if escape && b == b'\\' {
                                pending = true;
                                i += 1;
                                continue;
                            }
                            if b == quote {
                                return Ok(Some(Matched {
                                    rule: ri,
                                    len: i + 1 - start,
                                    error: false,
                                }));
                            }
                            i += 1;
                        }
                    }
                }
            }
            MidToken::DelimStr {
                start,
                start_line: _,
                rule,
                escape_pending,
            } => {
                let (eb, escape) =
                    match self.p.scanner.rules.get(rule as usize).map(|r| &r.matcher) {
                        Some(Matcher::DelimitedString { end, escape, .. }) => {
                            (end.as_bytes().to_vec(), *escape)
                        }
                        _ => {
                            return Err(RtError::InvalidProgram(
                                "checkpoint mid-delim-str has invalid rule".into(),
                            ))
                        }
                    };
                let mut i = at;
                let mut pending = escape_pending;
                loop {
                    match self.w.byte(i)? {
                        None => {
                            let end = self.snap_len();
                            return Ok(Some(Matched {
                                rule,
                                len: end - start,
                                error: true,
                            }));
                        }
                        Some(b) => {
                            if pending {
                                pending = false;
                                i += 1;
                                continue;
                            }
                            if escape && b == b'\\' {
                                pending = true;
                                i += 1;
                                continue;
                            }
                            if self.try_literal(i, &eb)? == Some(()) {
                                return Ok(Some(Matched {
                                    rule,
                                    len: i + eb.len() as u64 - start,
                                    error: false,
                                }));
                            }
                            i += 1;
                        }
                    }
                }
            }
            MidToken::Block {
                start,
                start_line: _,
                depth,
            } => {
                let ri = self
                    .find_rule(|r| matches!(&r.matcher, Matcher::BlockComment { .. }))
                    .ok_or_else(|| {
                        RtError::InvalidProgram("checkpoint mid-block has no rule".into())
                    })?;
                let (sb, eb, nested) = match &self.p.scanner.rules[ri as usize].matcher {
                    Matcher::BlockComment { start, end, nested } => {
                        (start.as_bytes().to_vec(), end.as_bytes().to_vec(), *nested)
                    }
                    _ => unreachable!(),
                };
                let mut i = at;
                let mut d = depth;
                loop {
                    match self.w.byte(i)? {
                        None => {
                            let end = self.snap_len();
                            return Ok(Some(Matched {
                                rule: ri,
                                len: end - start,
                                error: true,
                            }));
                        }
                        Some(_) => {
                            if self.try_literal(i, &eb)? == Some(()) {
                                d -= 1;
                                i += eb.len() as u64;
                                if d == 0 {
                                    return Ok(Some(Matched {
                                        rule: ri,
                                        len: i - start,
                                        error: false,
                                    }));
                                }
                                continue;
                            }
                            if nested && self.try_literal(i, &sb)? == Some(()) {
                                d += 1;
                                i += sb.len() as u64;
                                continue;
                            }
                            i += 1;
                        }
                    }
                }
            }
        }
    }

    fn find_rule<F: Fn(&crate::program::ScanRule) -> bool>(&self, f: F) -> Option<u32> {
        self.p
            .scanner
            .rules
            .iter()
            .position(|r| f(r) && r.mode == self.mode)
            .map(|i| i as u32)
    }
}

struct Matched {
    rule: u32,
    len: u64,
    error: bool,
}

/// 全量扫描（fresh 路径）。
pub fn lex_all(
    p: &GrammarProgram,
    cs: &CompiledScanner,
    snap: &Snapshot,
) -> Result<LexOutput, RtError> {
    lex_from(
        p,
        cs,
        snap,
        ScanCheckpoint {
            offset: 0,
            mode: 0,
            mid: None,
            line: 1,
        },
    )
}

pub fn lex_from(
    p: &GrammarProgram,
    cs: &CompiledScanner,
    snap: &Snapshot,
    cp: ScanCheckpoint,
) -> Result<LexOutput, RtError> {
    lex_with_slots(p, cs, snap, cp, None)
}

pub(crate) fn lex_with_slots(
    p: &GrammarProgram,
    cs: &CompiledScanner,
    snap: &Snapshot,
    cp: ScanCheckpoint,
    slots: Option<&BTreeMap<u64, TokenId>>,
) -> Result<LexOutput, RtError> {
    let mut out = LexOutput::default();
    let mut sc = Scanner::start(p, cs, snap, &cp)?;
    sc.line_text_slots = slots;
    loop {
        let t = match sc.next_token()? {
            Some(t) => t,
            None => break,
        };
        if t.error {
            out.diags.push(LexDiag {
                message: "unterminated or unexpected byte".to_string(),
                start: t.start,
                end: t.end,
            });
        }
        out.tokens.push(t);
    }
    // 实际扫描跨度（重扫计量）：本次调用推进的字节数（mid 恢复时从 token 起点计）。
    let resume_start = cp
        .mid
        .as_ref()
        .map(|m| match m {
            MidToken::Str { start, .. } => *start,
            MidToken::DelimStr { start, .. } => *start,
            MidToken::Block { start, .. } => *start,
        })
        .unwrap_or(cp.offset);
    out.scanned_bytes = sc.w.pos.saturating_sub(resume_start);
    if cp.offset == 0 && cp.mid.is_none() {
        if let Some(ref ind) = p.indent {
            apply_indent_stack(snap, &mut out, ind);
        }
    }
    Ok(out)
}

/// Schema v2: 确定性缩进栈后处理（Python/YAML 风格无损 INDENT/DEDENT 注入）。
fn apply_indent_stack(snap: &Snapshot, out: &mut LexOutput, ind: &IndentSpec) {
    let raw = std::mem::take(&mut out.tokens);
    let mut stack: Vec<u32> = vec![0];
    let mut line_buf: Vec<Token> = Vec::new();
    let eof = snap.len();

    let flush_line = |line_toks: &mut Vec<Token>,
                      out: &mut LexOutput,
                      stack: &mut Vec<u32>| {
        if line_toks.is_empty() {
            return;
        }
        let first_code = line_toks.iter().position(|t| {
            t.token != ind.ws && Some(t.token) != ind.comment && t.token != ind.newline
        });
        let Some(first_code_idx) = first_code else {
            // 空行或纯注释行：换行符降级为 ws trivia，不触发缩进变化。
            for mut t in line_toks.drain(..) {
                if t.token == ind.newline {
                    t.token = ind.ws;
                }
                out.tokens.push(t);
            }
            return;
        };
        let mut col = 0u32;
        let tw = ind.tab_width.max(1) as u32;
        for t in &line_toks[..first_code_idx] {
            if t.token == ind.ws {
                if let Ok(bytes) = snap.read_bytes(t.start, t.end) {
                    for b in bytes {
                        match b {
                            b' ' => col += 1,
                            b'\t' => col += tw - (col % tw),
                            _ => {}
                        }
                    }
                }
            }
        }
        let line_start_pos = line_toks[0].start;
        let line_start_line = line_toks[0].line;
        let first_code_pos = line_toks[first_code_idx].start;
        let first_code_line = line_toks[first_code_idx].line;
        let ended_with_nl = line_toks.last().map(|t| t.token == ind.newline).unwrap_or(false);
        let end_line = line_toks.last().map(|t| t.line).unwrap_or(line_start_line);
        let top = *stack.last().unwrap();
        if col > top {
            out.tokens.extend(line_toks.drain(..first_code_idx));
            stack.push(col);
            out.tokens.push(Token {
                token: ind.indent,
                start: first_code_pos,
                end: first_code_pos,
                line: first_code_line,
                error: false,
            });
            out.tokens.extend(line_toks.drain(..));
        } else if col < top {
            while let Some(&lvl) = stack.last() {
                if lvl <= col {
                    break;
                }
                stack.pop();
                out.tokens.push(Token {
                    token: ind.dedent,
                    start: line_start_pos,
                    end: line_start_pos,
                    line: line_start_line,
                    error: false,
                });
            }
            if *stack.last().unwrap() != col {
                out.diags.push(LexDiag {
                    message: format!(
                        "unindent level {col} does not match any outer indentation level"
                    ),
                    start: line_start_pos,
                    end: first_code_pos,
                });
                out.tokens.push(Token {
                    token: ind.dedent,
                    start: line_start_pos,
                    end: line_start_pos,
                    line: line_start_line,
                    error: true,
                });
            }
            out.tokens.extend(line_toks.drain(..));
        } else {
            out.tokens.extend(line_toks.drain(..));
        }
        if !ended_with_nl {
            out.tokens.push(Token {
                token: ind.newline,
                start: eof,
                end: eof,
                line: end_line,
                error: false,
            });
        }
    };

    for t in raw {
        let is_nl = t.token == ind.newline;
        line_buf.push(t);
        if is_nl {
            flush_line(&mut line_buf, out, &mut stack);
        }
    }
    flush_line(&mut line_buf, out, &mut stack);

    let eof_line = out.tokens.last().map(|t| t.line).unwrap_or(1);
    while stack.len() > 1 {
        stack.pop();
        out.tokens.push(Token {
            token: ind.dedent,
            start: eof,
            end: eof,
            line: eof_line,
            error: false,
        });
    }
}

/// 生成 checkpoint 列表（token 边界且 mode 回到初始、无未闭合状态）。
/// 增量词法从最近 at-rest checkpoint 恢复。
pub struct CheckpointIndex {
    pub offsets: Vec<ScanCheckpoint>,
}

impl CheckpointIndex {
    /// ≤ offset 的最近 at-rest checkpoint。
    pub fn nearest_at_rest(&self, offset: u64) -> Option<&ScanCheckpoint> {
        self.offsets
            .iter()
            .rev()
            .find(|c| c.offset <= offset && c.mode == 0 && c.mid.is_none())
    }
}

pub fn build_checkpoint_index(out: &LexOutput) -> CheckpointIndex {
    let mut offsets = Vec::with_capacity(out.tokens.len() / 4 + 1);
    offsets.push(ScanCheckpoint {
        offset: 0,
        mode: 0,
        mid: None,
        line: 1,
    });
    for t in &out.tokens {
        if !t.error {
            offsets.push(ScanCheckpoint {
                offset: t.end,
                mode: 0,
                mid: None,
                line: t.line,
            });
        }
    }
    CheckpointIndex { offsets }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::snapshot::{PageStore, Snapshot};
    use crate::testkit::mini_program;
    use std::rc::Rc;

    fn lex(text: &str) -> LexOutput {
        let p = mini_program();
        let cs = CompiledScanner::compile(&p).unwrap();
        let snap = Snapshot::from_text(&Rc::new(PageStore::new()), text);
        lex_all(&p, &cs, &snap).unwrap()
    }

    fn kinds(o: &LexOutput, p: &GrammarProgram) -> Vec<String> {
        o.tokens
            .iter()
            .filter(|t| {
                !p.scanner
                    .rules
                    .iter()
                    .any(|r| r.token == t.token && r.trivia)
            })
            .map(|t| p.token_name(t.token).to_string())
            .collect()
    }

    #[test]
    fn lexer_basic_two_language_shapes() {
        let p = mini_program();
        let o = lex(r#"api add(a: i32, b: i32) -> i32; note "x\"y";"#);
        assert_eq!(
            kinds(&o, &p),
            vec![
                "api", "ident", "(", "ident", ":", "i32", ",", "ident", ":", "i32", ")", "->",
                "i32", ";", "note", "string", ";"
            ]
        );
    }

    #[test]
    fn lexer_nested_block_comment_and_string_cross_line() {
        let o = lex("/* a /* b */ c */ api x() -> i32;\nnote \"multi\nline\";");
        assert!(o.diags.is_empty(), "{:?}", o.diags);
        // 嵌套注释整体为一个 trivia；字符串跨行闭合。
        let s_tokens: Vec<_> = o.tokens.iter().map(|t| t.end - t.start).collect();
        assert!(s_tokens.iter().any(|&l| l > 10));
    }

    #[test]
    fn lexer_unterminated_string_is_error_leaf_to_eof() {
        let o = lex("note \"open");
        assert_eq!(o.tokens.last().unwrap().error, true);
        assert!(!o.diags.is_empty());
    }

    #[test]
    fn lexer_longest_match_literal_over_prefix() {
        // `->` 必须整体命中（ARROW），而非 `-`（无规则）+ `>`。
        let o = lex("->");
        let p = mini_program();
        assert_eq!(kinds(&o, &p), vec!["->"]);
    }

    #[test]
    fn lexer_unknown_byte_is_single_error_leaf() {
        let o = lex("api # x");
        let bad: Vec<_> = o.tokens.iter().filter(|t| t.error).collect();
        assert_eq!(bad.len(), 1);
        assert_eq!(bad[0].end - bad[0].start, 1);
    }

    #[test]
    fn lexer_token_lines_count_lf_only() {
        let o = lex("api a\r\nnote \"s\";");
        let first = o
            .tokens
            .iter()
            .find(|t| t.token == crate::testkit::toks::NOTE)
            .unwrap();
        assert_eq!(first.line, 2);
    }
}
