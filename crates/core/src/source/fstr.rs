//! PLAN-964 (L-22/FStr): the front-door f-string desugar.
//!
//! `f"..."` is not a grammar token — the old language lexed it as one
//! `FStrStart` token, but the ACE scanner only knows plain `str-lit`. The
//! desugar runs on the SOURCE TEXT before the grammar parses: every
//! `f"lit $ident lit2 ${expr} lit3"` becomes an `__fstr(...)` call whose
//! parts are ordinary string literals (raw text, escapes preserved) plus
//! the raw `$ident` / `${expr}` source fragments — the main parser then
//! parses the interpolation expressions naturally (no sub-parser needed).
//!
//! The `__fstr` builtin resolver (resolve.rs) flattens the parts into the
//! TextConcat chain with TextDisplay for `int` parts, in source order,
//! each interpolation evaluated exactly once (the concat chain is
//! left-associative — side effects run left-to-right).
//!
//! Known M2-A boundary: the transform rewrites the source, so spans INSIDE
//! an f-string may shift (diagnostics still identify the construct; spans
//! outside any f-string are byte-exact). The ordinary surface also admits
//! quoted literals inside `${...}` interpolation expressions. `\$` is a
//! literal dollar.


use std::ops::Range;

use super::SourceProfile;

fn is_ident_start(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_'
}
fn is_ident_char(c: u8) -> bool {
    is_ident_start(c) || c.is_ascii_digit()
}

/// One split part of an f-string: literal text (raw bytes) or an
/// interpolation source fragment.
pub(crate) enum Part {
    Text(String, Range<usize>),
    Expr(Range<usize>),
}

/// PLAN-1188（T-04）：f-string 词法/语法脱糖失败，携带原源码精确字节 span。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FStrError {
    pub message: String,
    pub span: crate::atom_text::Span,
}

/// Split one inline formatted literal while retaining its original byte ranges.
pub(crate) fn split_fstring(src: &str) -> Result<Vec<Part>, String> {
    split_fstring_dialect(src, 0, false, false).map(|(parts, _)| parts)
}

/// Scan an f-string starting at `f"` in `src[i..]`; return the split parts
/// and the byte length consumed (through the closing quote).
/// PLAN-968: the scheduler face additionally admits the task sources'
/// legacy bare-brace interpolation `{ident}` (idents only); the shared
/// `$ident` / `${expr}` dialect stays byte-identical everywhere else.
fn split_fstring_dialect(
    src: &str,
    i: usize,
    bare_braces: bool,
    quoted_interpolations: bool,
) -> Result<(Vec<Part>, usize), String> {
    let bytes = src.as_bytes();
    debug_assert!(bytes[i] == b'f');
    split_quoted_dialect(src, i + 2, b'"', bare_braces, quoted_interpolations, i)
        .map_err(|e| e.message)
}

/// PLAN-980（B-DIALECT-I）：widget 方言反引号 f-string 的分割（`` `text ${expr}` `
/// ——auto-ui 传统工程形）。`start` 指向开引号后首字节；`origin` 仅为长度合计。
fn split_widget_fstring(src: &str, start: usize) -> Result<(Vec<Part>, usize), String> {
    let bytes = src.as_bytes();
    debug_assert!(bytes[start - 1] == b'`');
    split_quoted_dialect(src, start, b'`', false, false, start - 1).map_err(|e| e.message)
}

fn split_quoted_dialect(
    src: &str,
    start: usize,
    quote: u8,
    bare_braces: bool,
    quoted_interpolations: bool,
    origin: usize,
) -> Result<(Vec<Part>, usize), FStrError> {
    split_quoted_dialect_inner(
        src,
        start,
        quote,
        bare_braces,
        quoted_interpolations,
        false,
        origin,
    )
}

fn split_quoted_dialect_inner(
    src: &str,
    start: usize,
    quote: u8,
    bare_braces: bool,
    quoted_interpolations: bool,
    auto_backtick: bool,
    origin: usize,
) -> Result<(Vec<Part>, usize), FStrError> {
    use crate::atom_text::Span;
    let err = |message: &str, s: usize, e: usize| FStrError {
        message: message.to_string(),
        span: Span { start: s, end: e },
    };
    let bytes = src.as_bytes();
    let mut j = start;
    let mut parts: Vec<Part> = Vec::new();
    let mut text = String::new();
    let mut text_start = start;
    let mut closed = false;
    while j < bytes.len() {
        let c = bytes[j];
        match c {
            b'\\' => {
                if auto_backtick && j + 1 < bytes.len() {
                    match bytes[j + 1] {
                        b'`' => {
                            text.push('`');
                            j += 2;
                        }
                        b'$' => {
                            text.push('$');
                            j += 2;
                        }
                        b'"' => {
                            text.push('\\');
                            text.push('"');
                            j += 2;
                        }
                        _ => {
                            let ch = src[j + 1..].chars().next().unwrap();
                            text.push('\\');
                            text.push(ch);
                            j += 1 + ch.len_utf8();
                        }
                    }
                } else if j + 1 < bytes.len() && bytes[j + 1] == b'$' {
                    // escape: copy the escape verbatim (preserves the original
                    // decoding); `\$` becomes a literal-dollar pair `\\$`.
                    text.push('\\');
                    text.push('\\');
                    text.push('$');
                    j += 2;
                } else if j + 1 < bytes.len() {
                    let ch = src[j + 1..].chars().next().unwrap();
                    text.push('\\');
                    text.push(ch);
                    j += 1 + ch.len_utf8();
                } else {
                    j += 1;
                }
            }
            b'"' if auto_backtick => {
                text.push('\\');
                text.push('"');
                j += 1;
            }
            b'\n' if auto_backtick => {
                text.push('\\');
                text.push('n');
                j += 1;
            }
            b'\r' if auto_backtick => {
                text.push('\\');
                text.push('r');
                j += 1;
            }
            b'$' => {
                if !text.is_empty() {
                    parts.push(Part::Text(std::mem::take(&mut text), text_start..j));
                }
                // `$ident` (and chained `$ident.field` on the Auto face)
                if let Some(n) = bytes.get(j + 1) {
                    if is_ident_start(*n) {
                        let mut k = j + 1;
                        while k < bytes.len() && is_ident_char(bytes[k]) {
                            k += 1;
                        }
                        if quoted_interpolations {
                            while bytes.get(k) == Some(&b'.')
                                && bytes.get(k + 1).is_some_and(|&c| is_ident_start(c))
                            {
                                k += 1;
                                while k < bytes.len() && is_ident_char(bytes[k]) {
                                    k += 1;
                                }
                            }
                        }
                        parts.push(Part::Expr(j + 1..k));
                        j = k;
                        text_start = j;
                        continue;
                    }
                }
                // `${ expr }`
                if bytes.get(j + 1) == Some(&b'{') {
                    let mut depth = 1u32;
                    let mut k = j + 2;
                    while k < bytes.len() {
                        match bytes[k] {
                            b'{' => depth += 1,
                            b'}' => {
                                depth -= 1;
                                if depth == 0 {
                                    break;
                                }
                            }
                            q @ (b'"' | b'\'') if quoted_interpolations => {
                                let end = quoted_end(src, k, q).ok_or_else(|| {
                                    err(
                                        "unterminated quoted literal in an FStr interpolation",
                                        k,
                                        bytes.len(),
                                    )
                                })?;
                                k = end;
                                continue;
                            }
                            b'"' => {
                                // no string literals inside `${...}` in this
                                // slice (a plain quote would fight the outer
                                // closing-quote scan).
                                return Err(err(
                                    "a quoted string inside an FStr interpolation is not in this profile",
                                    k,
                                    k + 1,
                                ));
                            }
                            _ => {}
                        }
                        let ch = src[k..].chars().next().unwrap();
                        k += ch.len_utf8();
                    }
                    if depth != 0 || k >= bytes.len() {
                        return Err(err(
                            "unterminated `${` interpolation in an FStr",
                            j,
                            bytes.len(),
                        ));
                    }
                    if src[j + 2..k].trim().is_empty() {
                        return Err(err(
                            "empty `${}` interpolation in an FStr",
                            j,
                            k + 1,
                        ));
                    }
                    parts.push(Part::Expr(j + 2..k));
                    j = k + 1;
                    text_start = j;
                    continue;
                }
                // a bare `$` not followed by ident or `{` is a literal.
                text_start = j;
                text.push('$');
                j += 1;
            }
            c if c == quote => {
                if !text.is_empty() {
                    parts.push(Part::Text(std::mem::take(&mut text), text_start..j));
                }
                closed = true;
                j += 1;
                break;
            }
            // PLAN-968: the scheduler face's legacy `{ident}` form.
            b'{' if bare_braces && bytes.get(j + 1).is_some_and(|n| is_ident_start(*n)) => {
                let mut k = j + 1;
                while k < bytes.len() && is_ident_char(bytes[k]) {
                    k += 1;
                }
                if bytes.get(k) == Some(&b'}') {
                    if !text.is_empty() {
                        parts.push(Part::Text(std::mem::take(&mut text), text_start..j));
                    }
                    parts.push(Part::Expr(j + 1..k));
                    j = k + 1;
                    text_start = j;
                    continue;
                }
                text.push('{');
                j += 1;
            }
            _ => {
                let ch = src[j..].chars().next().unwrap();
                text.push(ch);
                j += ch.len_utf8();
            }
        }
    }
    if !closed {
        let msg = if quote == b'`' {
            "unterminated backtick f-string"
        } else {
            "unterminated f-string"
        };
        return Err(err(msg, origin, bytes.len()));
    }
    if parts.is_empty() {
        // An empty f-string `f""` / `` `` still yields one empty literal part.
        parts.push(Part::Text(String::new(), start..start));
    }
    Ok((parts, j - origin))
}

/// Desugar every `f"..."` in `src`. A parse-stage error string on a
/// malformed f-string; the caller maps it to a `source.fstr-syntax`
/// diagnostic.
/// PLAN-968: the scheduler face's f-string desugar (adds the legacy
/// bare-brace `{ident}` interpolation of the task sources).
pub fn desugar_fstrings_sched(src: &str) -> Result<String, String> {
    desugar_fstrings_dialect(src, true, false, false, true, None).map_err(|e| e.message)
}

pub fn desugar_fstrings(src: &str) -> Result<String, String> {
    desugar_fstrings_dialect(src, false, false, false, true, None).map_err(|e| e.message)
}

#[derive(Debug)]
pub(crate) struct SourceRewrite {
    original: std::ops::Range<usize>,
    projected: std::ops::Range<usize>,
}

pub(crate) fn restore_span(
    edits: &[SourceRewrite],
    span: crate::atom_text::Span,
) -> crate::atom_text::Span {
    let position = |offset: usize, end: bool| {
        let count = edits.partition_point(|edit| edit.projected.start <= offset);
        let Some(edit) = count.checked_sub(1).map(|index| &edits[index]) else {
            return offset;
        };
        if offset == edit.projected.start {
            edit.original.start
        } else if offset < edit.projected.end {
            if end {
                edit.original.end
            } else {
                edit.original.start
            }
        } else {
            edit.original.end + offset - edit.projected.end
        }
    };
    crate::atom_text::Span {
        start: position(span.start, false),
        end: position(span.end, true),
    }
}

/// PLAN-1188（T-04）：Auto 与 AutoPackages 面的统一 FStr 脱糖——接受 `f"..."` 与
/// 反引号 `` `...` ``（同时保留紧跟 `fn` 关键字的反引号运算符名如 ``fn `+` ``），
/// 记录 `SourceRewrite` 映射并在格式/插值非法时带原源码精确 span 拒绝。
pub(crate) fn desugar_fstrings_auto(src: &str) -> Result<(String, Vec<SourceRewrite>), FStrError> {
    let mut edits = Vec::new();
    let output = desugar_fstrings_dialect(src, false, true, true, true, Some(&mut edits))?;
    Ok((output, edits))
}

/// PLAN-1215 (`A30 auto-get`): `age-package` parses `f"..."` natively via `age-format-string`,
/// so only backtick template strings `` `...` `` are desugared to `__fstr(...)` with span rewrites.
/// SP3-C (`PLAN-1314`): promote plain `"text ${expr}"` inside `view { ... }` blocks to
/// `f"text ${expr}"` before backtick desugaring so `age-format-string` parses them natively.
pub(crate) fn desugar_backticks_age(src: &str) -> Result<(String, Vec<SourceRewrite>), FStrError> {
    let (promoted, promo_edits) = promote_view_interpolated_strings_with_rewrites(src);
    let mut bt_edits = Vec::new();
    let output = desugar_fstrings_dialect(&promoted, false, true, true, false, Some(&mut bt_edits))
        .map_err(|mut err| {
            if !promo_edits.is_empty() {
                err.span = restore_span(&promo_edits, err.span);
            }
            err
        })?;
    if promo_edits.is_empty() {
        return Ok((output, bt_edits));
    }
    if bt_edits.is_empty() {
        return Ok((output, promo_edits));
    }
    let mut combined = Vec::with_capacity(promo_edits.len() + bt_edits.len());
    for bt in &bt_edits {
        let orig = restore_span(
            &promo_edits,
            crate::atom_text::Span {
                start: bt.original.start,
                end: bt.original.end,
            },
        );
        combined.push(SourceRewrite {
            original: orig.start..orig.end,
            projected: bt.projected.clone(),
        });
    }
    for p in &promo_edits {
        let mut delta: isize = 0;
        for bt in &bt_edits {
            if bt.original.end <= p.projected.start {
                delta += bt.projected.len() as isize - bt.original.len() as isize;
            }
        }
        let proj_start = (p.projected.start as isize + delta) as usize;
        let proj_end = (p.projected.end as isize + delta) as usize;
        combined.push(SourceRewrite {
            original: p.original.clone(),
            projected: proj_start..proj_end,
        });
    }
    combined.sort_by_key(|e| e.projected.start);
    Ok((output, combined))
}

/// PLAN-1188（T-04）：判断 `pos` 处的反引号是否紧跟 `fn` 关键字（即 PLAN-1136 的
/// `op-name` 运算符方法名 ``fn `+` ``），非重叠分流避免破坏运算符方法语法与诊断。
fn preceded_by_fn_keyword(src: &str, pos: usize) -> bool {
    let bytes = src.as_bytes();
    let mut k = pos;
    while k > 0 && matches!(bytes[k - 1], b' ' | b'\t' | b'\r' | b'\n') {
        k -= 1;
    }
    k >= 2 && &bytes[k - 2..k] == b"fn" && (k == 2 || !is_ident_char(bytes[k - 3]))
}

fn quoted_end(src: &str, start: usize, quote: u8) -> Option<usize> {
    let mut pos = start + 1;
    let bytes = src.as_bytes();
    while let Some(&c) = bytes.get(pos) {
        pos += 1;
        if c == quote {
            return Some(pos);
        }
        if c == b'\\' {
            pos += src.get(pos..)?.chars().next()?.len_utf8();
        }
    }
    None
}

/// PLAN-980（B-DIALECT-I）：widget 工程源的反引号 f-string desugar。逐字节扫描：
/// 跳过行注释/普通字符串/字符字面量/`f"` 形，把每个 `` `...` `` 重写为
/// `__fstr(...)`（与 `f"..."` 同一生成物）。与 PLAN-964 同边界：f-string 内部
/// span 可能移位（诊断仍指认构造）；外部字节保持。
pub fn desugar_fstrings_widget(src: &str) -> Result<String, String> {
    let bytes = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if c == b'/' && bytes.get(i + 1) == Some(&b'/') {
            let end = src[i..]
                .find('\n')
                .map(|p| i + p + 1)
                .unwrap_or(bytes.len());
            out.push_str(&src[i..end]);
            i = end;
            continue;
        }
        if c == b'"' {
            let mut j = i + 1;
            while j < bytes.len() {
                match bytes[j] {
                    b'\\' => {
                        j += 1;
                        if j < bytes.len() {
                            j += src[j..].chars().next().unwrap().len_utf8();
                        }
                    }
                    b'"' => {
                        j += 1;
                        break;
                    }
                    _ => j += 1,
                }
            }
            let j = j.min(bytes.len());
            out.push_str(&src[i..j]);
            i = j;
            continue;
        }
        if c == b'\'' {
            let mut j = i + 1;
            while j < bytes.len() {
                match bytes[j] {
                    b'\\' => {
                        j += 1;
                        if j < bytes.len() {
                            j += src[j..].chars().next().unwrap().len_utf8();
                        }
                    }
                    b'\'' => {
                        j += 1;
                        break;
                    }
                    _ => j += 1,
                }
            }
            let j = j.min(bytes.len());
            out.push_str(&src[i..j]);
            i = j;
            continue;
        }
        if c == b'`' {
            let (parts, _len) = match split_widget_fstring(src, i + 1) {
                Ok(x) => x,
                Err(e) => return Err(e),
            };
            out.push_str("__fstr(");
            let mut first = true;
            for p in parts {
                if !first {
                    out.push_str(", ");
                }
                first = false;
                match p {
                    Part::Text(t, _) => {
                        out.push('"');
                        for ch in t.chars() {
                            if ch == '"' || ch == '\\' {
                                out.push('\\');
                            }
                            out.push(ch);
                        }
                        out.push('"');
                    }
                    Part::Expr(range) => out.push_str(&src[range]),
                }
            }
            out.push(')');
            // advance past the closing backtick
            let mut j = i + 1;
            while j < bytes.len() && bytes[j] != b'`' {
                j += 1;
            }
            i = (j + 1).min(bytes.len());
            continue;
        }
        let ch = src[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    Ok(out)
}

fn desugar_fstrings_dialect(
    src: &str,
    bare_braces: bool,
    quoted_interpolations: bool,
    allow_backtick: bool,
    desugar_f_prefix: bool,
    mut edits: Option<&mut Vec<SourceRewrite>>,
) -> Result<String, FStrError> {
    let bytes = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        // line comment — copy verbatim
        if c == b'/' && bytes.get(i + 1) == Some(&b'/') {
            let end = src[i..]
                .find('\n')
                .map(|p| i + p + 1)
                .unwrap_or(bytes.len());
            out.push_str(&src[i..end]);
            i = end;
            continue;
        }
        // plain string literal — copy verbatim (may contain `f"` or `` ` `` text)
        if c == b'"' {
            let mut j = i + 1;
            while j < bytes.len() {
                match bytes[j] {
                    b'\\' => {
                        j += 1;
                        if j < bytes.len() {
                            j += src[j..].chars().next().unwrap().len_utf8();
                        }
                    }
                    b'"' => {
                        j += 1;
                        break;
                    }
                    _ => j += 1,
                }
            }
            if j > bytes.len() {
                j = bytes.len();
            }
            out.push_str(&src[i..j]);
            i = j;
            continue;
        }
        // char literal — copy verbatim (may contain `'` escapes or `` ` ``)
        if c == b'\'' {
            let mut j = i + 1;
            while j < bytes.len() {
                match bytes[j] {
                    b'\\' => {
                        j += 1;
                        if j < bytes.len() {
                            j += src[j..].chars().next().unwrap().len_utf8();
                        }
                    }
                    b'\'' => {
                        j += 1;
                        break;
                    }
                    b'\n' => break,
                    _ => j += 1,
                }
            }
            let j = j.min(bytes.len());
            out.push_str(&src[i..j]);
            i = j;
            continue;
        }
        // PLAN-1188（T-04）：Auto / AutoPackages 面的反引号 FStr `` `...` ``
        //（紧跟 `fn` 的运算符名 ``fn `+` `` 原样保留给 `op-name` 词法规则）。
        if allow_backtick && c == b'`' {
            if preceded_by_fn_keyword(src, i) {
                let mut j = i + 1;
                while j < bytes.len() && bytes[j] != b'`' && bytes[j] != b'\n' {
                    j += 1;
                }
                if j < bytes.len() && bytes[j] == b'`' {
                    j += 1;
                }
                out.push_str(&src[i..j]);
                i = j;
                continue;
            }
            let (parts, len) = split_quoted_dialect_inner(
                src,
                i + 1,
                b'`',
                bare_braces,
                quoted_interpolations,
                true,
                i,
            )?;
            let projected_start = out.len();
            out.push_str("__fstr(");
            let mut first = true;
            for p in parts {
                if !first {
                    out.push_str(", ");
                }
                first = false;
                match p {
                    Part::Text(t, _) => {
                        out.push('"');
                        out.push_str(&t);
                        out.push('"');
                    }
                    Part::Expr(range) => {
                        let inner = &src[range.clone()];
                        if inner.contains('`') || (desugar_f_prefix && inner.contains("f\"")) {
                            let nested = desugar_fstrings_dialect(
                                inner,
                                bare_braces,
                                quoted_interpolations,
                                allow_backtick,
                                desugar_f_prefix,
                                None,
                            )
                            .map_err(|mut e| {
                                e.span.start += range.start;
                                e.span.end += range.start;
                                e
                            })?;
                            out.push_str(&nested);
                        } else {
                            out.push_str(inner);
                        }
                    }
                }
            }
            if first {
                out.push_str("\"\"");
            }
            out.push(')');
            if let Some(edits) = edits.as_deref_mut() {
                edits.push(SourceRewrite {
                    original: i..i + len,
                    projected: projected_start..out.len(),
                });
            }
            i += len;
            continue;
        }
        // f-string start: `f"` with a non-ident char before the `f`
        if desugar_f_prefix
            && c == b'f'
            && bytes.get(i + 1) == Some(&b'"')
            && (i == 0 || !is_ident_char(bytes[i - 1]))
        {
            let (parts, len) = split_quoted_dialect_inner(
                src,
                i + 2,
                b'"',
                bare_braces,
                quoted_interpolations,
                false,
                i,
            )?;
            let projected_start = out.len();
            out.push_str("__fstr(");
            let mut first = true;
            for p in parts {
                if !first {
                    out.push_str(", ");
                }
                first = false;
                match p {
                    Part::Text(t, _) => {
                        out.push('"');
                        out.push_str(&t);
                        out.push('"');
                    }
                    Part::Expr(range) => {
                        let inner = &src[range.clone()];
                        if allow_backtick && (inner.contains('`') || inner.contains("f\"")) {
                            let nested = desugar_fstrings_dialect(
                                inner,
                                bare_braces,
                                quoted_interpolations,
                                allow_backtick,
                                desugar_f_prefix,
                                None,
                            )
                            .map_err(|mut e| {
                                e.span.start += range.start;
                                e.span.end += range.start;
                                e
                            })?;
                            out.push_str(&nested);
                        } else {
                            out.push_str(inner);
                        }
                    }
                }
            }
            if first {
                // an empty f-string `f""` still yields one empty literal.
                out.push_str("\"\"");
            }
            out.push(')');
            if let Some(edits) = edits.as_deref_mut() {
                edits.push(SourceRewrite {
                    original: i..i + len,
                    projected: projected_start..out.len(),
                });
            }
            i += len;
            continue;
        }
        let ch = src[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    Ok(out)
}

/// PLAN-982（B-CONFIG-I，V-CFG-TEMPLATE）：配置文档的模板插值 desugar。
///
/// 真实 `pac.at` 的写法是**普通字符串**里的 `${expr}`（legacy config 同样插值），
/// 以及节点头里的裸 `${expr}`（`lib ${name} {}`）。本函数把它们重写成与
/// `f"..."` **同一生成物** `__fstr(...)`：
/// - 字符串里的 `${…}` → `__fstr("前缀", expr, "后缀")`（前缀/后缀是原样文本）；
/// - 字符串外的裸 `${…}` → `__fstr("", expr)`（节点头因此成为"节点名 + 一个
///   文本实参"，与 legacy 的 `_arg0` 形状一致）。
///
/// 边界与既有 f-string 同一纪律：`${…}` 内不嵌套花括号、不含字符串字面量；
/// `\$` 是字面美元。行注释（`//`、config 面的 `#`）、块注释与字符字面量按原样
/// 复制（不误插值）。重写会移动 span（构造级诊断仍指认构造）。
/// PLAN-982（用户裁定 ①B）：节点位插值的**显式开关**——默认关，保持与 legacy
/// 逐字一致；`AUTO_ACE_TEMPLATE_NODE_INTERP=1|true|yes|ace` 时节点位的裸 `${…}`
/// 也重写成 `__fstr(expr)`，使 `lib ${name} {}` 真正插值。
pub const CONFIG_NODE_INTERP_ENV: &str = "AUTO_ACE_TEMPLATE_NODE_INTERP";

fn node_interp_enabled() -> bool {
    matches!(
        std::env::var(CONFIG_NODE_INTERP_ENV).as_deref(),
        Ok("1") | Ok("true") | Ok("yes") | Ok("ace")
    )
}

pub fn desugar_config_templates(src: &str) -> Result<String, String> {
    fn part_text(out: &mut String, t: &str) {
        out.push('"');
        out.push_str(t);
        out.push('"');
    }
    let bytes = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        // 行注释（`//` 与 config 面的 `#`）原样复制。
        if (c == b'/' && bytes.get(i + 1) == Some(&b'/')) || c == b'#' {
            let end = src[i..]
                .find('\n')
                .map(|p| i + p + 1)
                .unwrap_or(bytes.len());
            out.push_str(&src[i..end]);
            i = end;
            continue;
        }
        // 块注释原样复制。
        if c == b'/' && bytes.get(i + 1) == Some(&b'*') {
            let end = src[i..]
                .find("*/")
                .map(|p| i + p + 2)
                .unwrap_or(bytes.len());
            out.push_str(&src[i..end]);
            i = end;
            continue;
        }
        // 字符字面量原样复制。
        if c == b'\'' {
            let mut j = i + 1;
            while j < bytes.len() {
                match bytes[j] {
                    b'\\' => {
                        j += 1;
                        if j < bytes.len() {
                            j += src[j..].chars().next().unwrap().len_utf8();
                        }
                    }
                    b'\'' => {
                        j += 1;
                        break;
                    }
                    _ => j += 1,
                }
            }
            out.push_str(&src[i..j]);
            i = j;
            continue;
        }
        // 普通字符串：含未转义 `${` 时变成 `__fstr(...)`。
        if c == b'"' {
            let mut j = i + 1;
            let mut has_tpl = false;
            while j < bytes.len() {
                match bytes[j] {
                    b'\\' => {
                        j += 1;
                        if j < bytes.len() {
                            j += src[j..].chars().next().unwrap().len_utf8();
                        }
                    }
                    b'$' => {
                        if bytes.get(j + 1) == Some(&b'{') {
                            has_tpl = true;
                        }
                        j += 1;
                    }
                    b'"' => {
                        j += 1;
                        break;
                    }
                    _ => j += 1,
                }
            }
            if !has_tpl {
                out.push_str(&src[i..j]);
                i = j;
                continue;
            }
            let (parts, len) = split_quoted_dialect(src, i + 1, b'"', false, false, i)
                .map_err(|e| e.message)?;
            out.push_str("__fstr(");
            let mut first = true;
            for p in parts {
                if !first {
                    out.push_str(", ");
                }
                first = false;
                match p {
                    Part::Text(t, _) => part_text(&mut out, &t),
                    Part::Expr(range) => out.push_str(&src[range]),
                }
            }
            if first {
                out.push_str("\"\"");
            }
            out.push(')');
            i += len;
            continue;
        }
        // 字符串外的裸 `${expr}`：节点头里的模板占位。legacy config 在**节点头**
        // 不插值（实测 `lib ${name} {}` 的 id/`_arg0` 都是字面 `${name}`），所以
        // 这里重写成同文本的字符串字面量——head 变成普通字符串身份，投影层再按
        // `${…}` 形补一个 `_arg0` 实参（与 legacy 逐字一致）。
        if c == b'$' && bytes.get(i + 1) == Some(&b'{') {
            let mut depth = 0usize;
            let mut j = i + 1;
            let mut close = None;
            while j < bytes.len() {
                match bytes[j] {
                    b'{' => depth += 1,
                    b'}' => {
                        depth -= 1;
                        if depth == 0 {
                            close = Some(j);
                            break;
                        }
                    }
                    b'"' | b'\'' => {
                        return Err("`${…}` segments may not contain string literals".to_string())
                    }
                    _ => {}
                }
                j += 1;
            }
            let Some(close) = close else {
                return Err("unterminated `${…}` template segment".to_string());
            };
            // 位置决定语义（legacy 口径）：`key: ${x}` 是**取值位的插值**；
            // 节点头 `name ${x} {}` 是字面占位（legacy 实测不插值）。
            let mut back = i;
            while back > 0 && matches!(bytes[back - 1], b' ' | b'\t') {
                back -= 1;
            }
            let value_position = back > 0 && bytes[back - 1] == b':';
            if value_position {
                out.push_str("__fstr(");
                out.push_str(&src[i + 2..close]);
                out.push(')');
            } else if node_interp_enabled() {
                // PLAN-982（用户裁定 ①B）：开关打开时**节点位也插值**——与取值位
                // 同一生成物 `__fstr(expr)`；默认走下方字面量分支（legacy 对齐）。
                out.push_str("__fstr(");
                out.push_str(&src[i + 2..close]);
                out.push(')');
            } else {
                out.push('"');
                out.push_str(&src[i..=close]);
                out.push('"');
            }
            i = close + 1;
            continue;
        }
        let ch = src[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    Ok(out)
}
/// The profiles whose surfaces admit FStr (the textual family plus the
/// aggregates/closures collections surface — the FStr case corpus runs on
/// the aggregates compile entry).
pub fn profile_admits_fstr(profile: SourceProfile) -> bool {
    matches!(
        profile,
        SourceProfile::Text
            | SourceProfile::TextRecord
            | SourceProfile::HostConsole
            | SourceProfile::Collections
            | SourceProfile::Closures
            | SourceProfile::Numeric
            | SourceProfile::Aggregates
            | SourceProfile::Scheduler
            // PLAN-1078：Auto 面（aggregates 身份）同走 f-string 变换。
            | SourceProfile::Auto
            // PLAN-982（B-CONFIG-I）：配置文档模板插值走同一 f-string 变换。
            | SourceProfile::ConfigDocument
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fstr_basic_parts() {
        let src = r#"let s = f"Hello, $name""#;
        assert_eq!(
            desugar_fstrings(src).unwrap(),
            r#"let s = __fstr("Hello, ", name)"#
        );
    }

    #[test]
    fn fstr_expression_parts() {
        let src = r#"let s = f"Sum: ${a + b}, Product: ${a * b}""#;
        assert_eq!(
            desugar_fstrings(src).unwrap(),
            r#"let s = __fstr("Sum: ", a + b, ", Product: ", a * b)"#
        );
    }

    #[test]
    fn fstr_ignores_plain_strings_and_comments() {
        let src = "// f\"not an fstr\"\nlet x = \"f\"\nlet s = f\"a $b\"";
        let out = desugar_fstrings(src).unwrap();
        assert!(out.contains("// f\"not an fstr\""));
        assert!(out.contains("let x = \"f\""));
        assert!(out.contains("let s = __fstr(\"a \", b)"));
    }

    #[test]
    fn fstr_dollar_escape_is_literal() {
        let src = r#"let s = f"cost: \$5""#;
        assert_eq!(
            desugar_fstrings(src).unwrap(),
            r#"let s = __fstr("cost: \\$5")"#
        );
    }

    #[test]
    fn fstr_unterminated_rejects() {
        assert!(desugar_fstrings(r#"let s = f"no close"#).is_err());
    }

    #[test]
    fn fstr_empty() {
        assert_eq!(
            desugar_fstrings("let s = f\"\"").unwrap(),
            "let s = __fstr(\"\")"
        );
    }

    #[test]
    fn fstr_preserves_utf8_chars_and_char_literals() {
        let src = "fn main() int {\n print('界')\n eprint('😀')\n let s = f\"你好 ${x} 😀\"\n return 0\n}\n";
        let out = desugar_fstrings(src).unwrap();
        assert_eq!(
            out,
            "fn main() int {\n print('界')\n eprint('😀')\n let s = __fstr(\"你好 \", x, \" 😀\")\n return 0\n}\n"
        );
    }

    /// PLAN-1188（T-04）：Auto/AutoPackages 反引号 FStr —— 内置 `"`、`\n`、`` \` ``、`\$`、
    /// `${expr}` 内嵌引号与嵌套 FStr，同时不重叠 PLAN-1136 的 ``fn `+` `` 运算符名和 `'`'` 字符字面量。
    #[test]
    fn plan1188_backtick_fstr_escapes_interpolations_and_preserves_op_names() {
        // 原工程典型 JSON 反引号 FStr（含未转义双引号、\n 与 `${...}` 内引号）
        let src = "let j = `{\"role\":\"${role}\",\"items\":[${parts.join(\",\")}]}\\n`\n";
        let (out, edits) = desugar_fstrings_auto(src).unwrap();
        assert_eq!(
            out,
            "let j = __fstr(\"{\\\"role\\\":\\\"\", role, \"\\\",\\\"items\\\":[\", parts.join(\",\"), \"]}\\n\")\n"
        );
        assert_eq!(edits.len(), 1);
        // 转义 `` \` `` 与 `\$` 产生字面反引号与字面美元符号（不闭合/不插值）
        let esc = "let s = `tick \\` and cost \\$5 and $x`";
        let (out, _) = desugar_fstrings_auto(esc).unwrap();
        assert_eq!(out, "let s = __fstr(\"tick ` and cost $5 and \", x)");
        // 空反引号 FStr
        let (empty, _) = desugar_fstrings_auto("let e = ``").unwrap();
        assert_eq!(empty, "let e = __fstr(\"\")");
        // PLAN-1136 `fn `+`` 与字符字面量 `'`'` 均原样保留
        let op = "ext T { fn `+`(rhs T) T { return self } }\nlet c = '`'\nlet s = `ok $x`";
        let (out, edits) = desugar_fstrings_auto(op).unwrap();
        assert!(out.contains("fn `+`(rhs T)"), "op-name untouched: {out}");
        assert!(out.contains("let c = '`'"), "char literal untouched: {out}");
        assert!(out.contains("let s = __fstr(\"ok \", x)"), "fstr desugared: {out}");
        assert_eq!(edits.len(), 1);
        // 外部字节经 restore_span 还原回原位置
        let after_pos = out.len();
        let restored = restore_span(
            &edits,
            crate::atom_text::Span {
                start: after_pos,
                end: after_pos,
            },
        );
        assert_eq!(restored.start, op.len());
    }

    /// PLAN-1188（T-04）：畸形反引号 FStr、未闭合 `${` 与空 `${}` 均携原源码精确 span 具名拒绝。
    #[test]
    fn plan1188_backtick_fstr_errors_preserve_original_spans() {
        let unterminated = "let a = 1\nlet s = `hello ${x}";
        let err = desugar_fstrings_auto(unterminated).unwrap_err();
        assert_eq!(err.span.start, unterminated.find('`').unwrap());
        assert_eq!(err.span.end, unterminated.len());

        let unclosed_interp = "let s = `hello ${a + b`";
        let err = desugar_fstrings_auto(unclosed_interp).unwrap_err();
        assert_eq!(err.span.start, unclosed_interp.find("${").unwrap());

        let empty_interp = "let s = `hello ${ }`";
        let err = desugar_fstrings_auto(empty_interp).unwrap_err();
        assert_eq!(err.span.start, empty_interp.find("${").unwrap());
        assert_eq!(err.span.end, empty_interp.find('}').unwrap() + 1);
        assert!(err.message.contains("empty"));
    }

    #[test]
    fn sp3c_promote_view_interpolated_strings_promotes_only_view_blocks() {
        let src = r#"widget Counter {
    model {
        var keep str = "${not_view}"
        var count int = 0
    }
    view {
        text "Count: ${.count}" {}
        text f"Already: ${.count}" {}
        text "Escaped: \${.count}" {}
        text "${{.shown}}" {}
        text `${.count}` {}
    }
    on {
        .Inc -> {
            var s str = "${not_view_either}"
        }
    }
}"#;
        let out = promote_view_interpolated_strings(src);
        assert!(out.contains(r#"var keep str = "${not_view}""#));
        assert!(out.contains(r#"text f"Count: ${.count}" {}"#));
        assert!(out.contains(r#"text f"Already: ${.count}" {}"#));
        assert!(out.contains(r#"text "Escaped: \${.count}" {}"#));
        assert!(out.contains(r#"text "${{.shown}}" {}"#));
        assert!(out.contains("text `${.count}` {}"));
        assert!(out.contains(r#"var s str = "${not_view_either}""#));

        let desugared = desugar_widget_source(src).unwrap();
        assert!(desugared.contains(r#"__fstr("Count: ", .count)"#), "{desugared}");
    }

    #[test]
    fn sp3c_desugar_backticks_age_promotes_view_interp_and_composes_span_rewrites() {
        let src = concat!(
            "widget Counter {\n",
            "    model { var keep str = \"${not_view}\" }\n",
            "    view {\n",
            "        let ch = '{'\n",
            "        text \"Count: ${.count}\" {}\n",
            "        text `Tick: ${.tick}` {}\n",
            "    }\n",
            "    on { .Inc -> { var tail = \"END\" } }\n",
            "}\n",
        );
        let (out, edits) = desugar_backticks_age(src).unwrap();
        assert!(out.contains("var keep str = \"${not_view}\""));
        assert!(out.contains("text f\"Count: ${.count}\" {}"));
        assert!(out.contains("text __fstr(\"Tick: \", .tick) {}"));

        // Bytes before, between, and after both edits must map back exactly to `src`.
        let check_slice = |needle: &str| {
            let p_start = out.find(needle).unwrap();
            let p_end = p_start + needle.len();
            let restored = restore_span(
                &edits,
                crate::atom_text::Span {
                    start: p_start,
                    end: p_end,
                },
            );
            assert_eq!(&src[restored.start..restored.end], needle, "needle={needle}");
        };
        check_slice("keep");
        check_slice("Count: ${.count}");
        check_slice("\"END\"");
    }

    #[test]
    fn sp3c_promote_view_interpolated_strings_skips_style_entries() {
        let src = r#"widget Panel {
    view {
        col {
            style: "w-full max-h-[${.__panel_max_h}px]"
            my_style: "val ${.x}"
            text "Count: ${.count}" {}
        }
    }
}"#;
        let out = promote_view_interpolated_strings(src);
        assert!(
            out.contains(r#"style: "w-full max-h-[${.__panel_max_h}px]""#),
            "{out}"
        );
        assert!(out.contains(r#"my_style: f"val ${.x}""#), "{out}");
        assert!(out.contains(r#"text f"Count: ${.count}" {}"#), "{out}");
    }
}

/// Promote plain `"text ${expr}"` strings inside `view { ... }` blocks to `f"text ${expr}"`
/// while leaving `model {}`, `on {}`, `f"..."`, backticks, char literals, and comments untouched.
pub fn promote_view_interpolated_strings(src: &str) -> String {
    promote_view_interpolated_strings_with_rewrites(src).0
}

fn preceded_by_style_colon(prefix: &[u8]) -> bool {
    let mut k = prefix.len();
    while k > 0 && matches!(prefix[k - 1], b' ' | b'\t') {
        k -= 1;
    }
    if k == 0 || prefix[k - 1] != b':' {
        return false;
    }
    k -= 1;
    while k > 0 && matches!(prefix[k - 1], b' ' | b'\t') {
        k -= 1;
    }
    k >= 5
        && &prefix[k - 5..k] == b"style"
        && (k == 5 || !is_ident_char(prefix[k - 6]))
}

pub(crate) fn promote_view_interpolated_strings_with_rewrites(
    src: &str,
) -> (String, Vec<SourceRewrite>) {
    if !src.contains("${") {
        return (src.to_string(), Vec::new());
    }
    let bytes = src.as_bytes();
    let mut out = String::with_capacity(src.len() + 32);
    let mut edits = Vec::new();
    let mut i = 0usize;
    let mut brace_depth = 0usize;
    let mut view_depth: Option<usize> = None;
    let mut pending_view = false;

    while i < bytes.len() {
        let b = bytes[i];

        if b == b'/' && bytes.get(i + 1) == Some(&b'/') {
            let end = src[i..].find('\n').map(|off| i + off).unwrap_or(bytes.len());
            out.push_str(&src[i..end]);
            i = end;
            continue;
        }

        if b == b'/' && bytes.get(i + 1) == Some(&b'*') {
            let end = src[i + 2..]
                .find("*/")
                .map(|off| i + 2 + off + 2)
                .unwrap_or(bytes.len());
            out.push_str(&src[i..end]);
            i = end;
            continue;
        }

        if b == b'\'' {
            pending_view = false;
            let start = i;
            i += 1;
            while i < bytes.len() {
                match bytes[i] {
                    b'\\' => {
                        i += 1;
                        if i < bytes.len() {
                            i += src[i..].chars().next().map(char::len_utf8).unwrap_or(1);
                        }
                    }
                    b'\'' => {
                        i += 1;
                        break;
                    }
                    b'\n' => break,
                    _ => i += 1,
                }
            }
            let end = i.min(bytes.len());
            out.push_str(&src[start..end]);
            i = end;
            continue;
        }

        if b == b'`' {
            pending_view = false;
            let start = i;
            i += 1;
            let mut escaped = false;
            while i < bytes.len() {
                let ch = src[i..].chars().next().unwrap_or(char::REPLACEMENT_CHARACTER);
                i += ch.len_utf8();
                if escaped {
                    escaped = false;
                } else if ch == '\\' {
                    escaped = true;
                } else if ch == '`' {
                    break;
                }
            }
            out.push_str(&src[start..i]);
            continue;
        }

        if b == b'"' {
            pending_view = false;
            let prev_is_ident = i > 0
                && matches!(
                    bytes[i - 1],
                    b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'_'
                );
            let start = i;
            i += 1;
            let mut escaped = false;
            let mut has_interp = false;
            let mut has_invalid_interp = false;
            let mut in_interp = false;
            let mut interp_empty = true;
            let mut interp_depth = 0usize;
            while i < bytes.len() {
                let ch = src[i..].chars().next().unwrap_or(char::REPLACEMENT_CHARACTER);
                i += ch.len_utf8();
                if escaped {
                    escaped = false;
                    if in_interp && !ch.is_whitespace() {
                        interp_empty = false;
                    }
                    continue;
                }
                if ch == '\\' {
                    escaped = true;
                    continue;
                }
                if in_interp {
                    if ch == '{' {
                        if interp_empty {
                            has_invalid_interp = true;
                            in_interp = false;
                        } else {
                            interp_depth += 1;
                        }
                    } else if ch == '}' {
                        if interp_depth == 0 {
                            if !interp_empty {
                                has_interp = true;
                            }
                            in_interp = false;
                        } else {
                            interp_depth -= 1;
                        }
                    } else if ch == '"' {
                        has_interp = false;
                        break;
                    } else if !ch.is_whitespace() {
                        interp_empty = false;
                    }
                    continue;
                }
                if ch == '$' && bytes.get(i) == Some(&b'{') {
                    in_interp = true;
                    interp_empty = true;
                    interp_depth = 0;
                    i += 1;
                    continue;
                }
                if ch == '"' {
                    break;
                }
            }
            if view_depth.is_some()
                && !prev_is_ident
                && has_interp
                && !has_invalid_interp
                && !preceded_by_style_colon(&bytes[..start])
            {
                let proj_start = out.len();
                out.push('f');
                edits.push(SourceRewrite {
                    original: start..start,
                    projected: proj_start..proj_start + 1,
                });
            }
            out.push_str(&src[start..i]);
            continue;
        }

        if b.is_ascii_alphabetic() || b == b'_' {
            let start = i;
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            let word = &src[start..i];
            out.push_str(word);
            pending_view = view_depth.is_none() && word == "view";
            continue;
        }

        if b == b'{' {
            brace_depth += 1;
            if pending_view && view_depth.is_none() {
                view_depth = Some(brace_depth);
            }
            pending_view = false;
            out.push('{');
            i += 1;
            continue;
        }

        if b == b'}' {
            pending_view = false;
            if view_depth == Some(brace_depth) {
                view_depth = None;
            }
            brace_depth = brace_depth.saturating_sub(1);
            out.push('}');
            i += 1;
            continue;
        }

        if !b.is_ascii_whitespace() {
            pending_view = false;
        }
        let ch = src[i..].chars().next().unwrap_or(char::REPLACEMENT_CHARACTER);
        out.push(ch);
        i += ch.len_utf8();
    }
    (out, edits)
}

/// PLAN-105 T-02（U03 真语料）：widget 工程源**统一** f-string 脱糖入口——
/// 先反引号形（`` `text ${expr}` ``），再 `f"…"` 形。此前 component/包片段
/// 车道只脱反引号形，传统 AutoUI 源（012/013/016 的 `f"…${.x}…"`）解析期
/// 直接回滚。span 边界沿 PLAN-964：f-string 内部可能移位，外部字节保持。
pub fn desugar_widget_source(src: &str) -> Result<String, String> {
    let promoted = promote_view_interpolated_strings(src);
    let backticked = desugar_fstrings_widget(&promoted)?;
    desugar_fstrings(&backticked)
}
