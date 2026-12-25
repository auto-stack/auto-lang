//! Wave 2 literal decoders (mirrors `project.rs` L3958-4143, L15093-15163
//! and `lex.rs` L480-590).

use ace_source_ast::ast::{Arg, Expr, ExprKind, Ident, TypeWord};
use ace_source_ast::diag::{Diagnostic, Span, Stage};

use super::Wave2Cx;

pub const I32_MIN_MAG: u128 = 2147483648;
pub const I32_MAX: u128 = 2147483647;

fn utf8_len(b: u8) -> usize {
    match b {
        0x00..=0x7F => 1,
        0xC0..=0xDF => 2,
        0xE0..=0xEF => 3,
        0xF0..=0xF7 => 4,
        _ => 1,
    }
}

pub fn decode_str_value(inner: &[u8]) -> String {
    let mut value = String::new();
    let mut i = 0usize;
    while i < inner.len() {
        match inner[i] {
            b'\n' => {
                value.push('\n');
                i += 1;
            }
            b'\\' => {
                i += 1;
                if i >= inner.len() {
                    break;
                }
                match inner[i] {
                    b'n' => {
                        value.push('\n');
                        i += 1;
                    }
                    b't' => {
                        value.push('\t');
                        i += 1;
                    }
                    b'r' => {
                        value.push('\r');
                        i += 1;
                    }
                    b'0' => {
                        value.push('\0');
                        i += 1;
                    }
                    b'\\' => {
                        value.push('\\');
                        i += 1;
                    }
                    b'"' => {
                        value.push('"');
                        i += 1;
                    }
                    b'u' => {
                        i += 1;
                        if i < inner.len() && inner[i] == b'{' {
                            i += 1;
                        }
                        let mut hex = String::new();
                        while i < inner.len() && inner[i] != b'}' {
                            hex.push(inner[i] as char);
                            i += 1;
                        }
                        i += 1;
                        if let Some(ch) =
                            u32::from_str_radix(&hex, 16).ok().and_then(char::from_u32)
                        {
                            value.push(ch);
                        }
                    }
                    other => {
                        value.push(other as char);
                        i += 1;
                    }
                }
            }
            b if b < 0x80 => {
                value.push(b as char);
                i += 1;
            }
            _ => {
                let len = utf8_len(inner[i]);
                let slice = &inner[i..(i + len).min(inner.len())];
                if let Ok(s) = std::str::from_utf8(slice) {
                    value.push_str(s);
                }
                i += len;
            }
        }
    }
    value
}

pub fn decode_char_value(inner: &[u8]) -> u32 {
    if inner.is_empty() {
        return 0;
    }
    match inner[0] {
        b'\\' if inner.len() >= 2 => match inner[1] {
            b'n' => '\n' as u32,
            b't' => '\t' as u32,
            b'r' => '\r' as u32,
            b'0' => 0,
            b'\\' => '\\' as u32,
            b'\'' => '\'' as u32,
            b'u' => {
                let body = &inner[3..inner.len().saturating_sub(1)];
                u32::from_str_radix(&String::from_utf8_lossy(body), 16).unwrap_or(0)
            }
            _ => inner[1] as u32,
        },
        b if b < 0x80 => b as u32,
        _ => {
            let len = utf8_len(inner[0]);
            std::str::from_utf8(&inner[..len.min(inner.len())])
                .ok()
                .and_then(|s| s.chars().next())
                .map(|c| c as u32)
                .unwrap_or(0)
        }
    }
}

/// PLAN-1466: decode an `m`-suffixed arbitrary-precision decimal literal
/// (`0.1m`, `42m`, `1_000.25m`, `123456789012345678901234567890.5m`, `1.5e20m`)
/// directly into `Decimal.from_str("<canonical>")` with zero floating-point
/// intermediate rounding and zero digit limit.
fn try_decode_decimal_literal(raw: &str, neg: bool, span: Span) -> Option<Result<ExprKind, String>> {
    if raw.starts_with("0x") || raw.starts_with("0b") || !raw.ends_with('m') {
        return None;
    }
    let body = &raw[..raw.len() - 1];
    if body.is_empty() {
        return Some(Err(format!("decimal literal `{raw}` carries no digits")));
    }
    let exp_pos = body.find(|c| c == 'e' || c == 'E');
    let (mantissa, exp_part) = match exp_pos {
        Some(idx) => (&body[..idx], Some(&body[idx + 1..])),
        None => (body, None),
    };
    let mut dot_count = 0usize;
    let mut int_digits = 0usize;
    let mut frac_digits = 0usize;
    for ch in mantissa.chars() {
        if ch == '_' {
            continue;
        }
        if ch == '.' {
            dot_count += 1;
            if dot_count > 1 {
                return Some(Err(format!("decimal literal `{raw}` is not a valid decimal")));
            }
            continue;
        }
        if ch.is_ascii_digit() {
            if dot_count == 0 {
                int_digits += 1;
            } else {
                frac_digits += 1;
            }
        } else {
            return Some(Err(format!("decimal literal `{raw}` is not a valid decimal")));
        }
    }
    if int_digits == 0 || (dot_count == 1 && frac_digits == 0) {
        return Some(Err(format!("decimal literal `{raw}` is not a valid decimal")));
    }
    let mut canon = String::with_capacity(body.len() + 1);
    if neg {
        canon.push('-');
    }
    for ch in mantissa.chars() {
        if ch != '_' {
            canon.push(ch);
        }
    }
    if let Some(exp) = exp_part {
        let mut exp_digits = 0usize;
        let mut exp_clean = String::new();
        for ch in exp.chars() {
            if ch == '_' {
                continue;
            }
            if ch.is_ascii_digit() {
                exp_digits += 1;
                exp_clean.push(ch);
            } else {
                return Some(Err(format!("decimal literal `{raw}` has invalid exponent")));
            }
        }
        if exp_digits == 0 || exp_clean.parse::<i32>().is_err() {
            return Some(Err(format!("decimal literal `{raw}` has invalid exponent")));
        }
        canon.push('e');
        canon.push_str(&exp_clean);
    }
    Some(Ok(ExprKind::MethodCall {
        recv: Box::new(Expr {
            kind: ExprKind::Var(Ident {
                name: "Decimal".to_string(),
                span,
            }),
            span,
        }),
        name: Ident {
            name: "from_str".to_string(),
            span,
        },
        args: vec![Arg::Pos(Expr {
            kind: ExprKind::StrLit(canon),
            span,
        })],
        instance: None,
    }))
}

pub fn decode_typed_literal_neg(raw: &str, neg: bool, span: Span) -> Result<ExprKind, String> {
    if let Some(res) = try_decode_decimal_literal(raw, neg, span) {
        return res;
    }
    if !neg {
        return decode_typed_literal(raw, span);
    }
    let body = raw
        .strip_prefix("0x")
        .map(|b| (16u32, b))
        .or_else(|| raw.strip_prefix("0b").map(|b| (2u32, b)))
        .unwrap_or((10u32, raw));
    let digits_only: String = body
        .1
        .chars()
        .take_while(|c| {
            c.is_ascii_digit()
                || (body.0 == 16 && c.to_ascii_lowercase() >= 'a' && c.to_ascii_lowercase() <= 'f')
                || *c == '_'
        })
        .filter(|c| *c != '_')
        .collect();
    let mag: u128 = u128::from_str_radix(&digits_only, body.0).unwrap_or(u128::MAX);
    for (suffix, word, bits) in [
        ("i8", TypeWord::I8, 8u32),
        ("i32", TypeWord::Int, 32),
        ("i64", TypeWord::I64, 64),
    ] {
        if body.1.ends_with(suffix) && mag == 1u128 << (bits - 1) {
            return Ok(ExprKind::TypedLit {
                ty: word,
                bits: 1u64 << (bits - 1),
            });
        }
    }
    let kind = decode_typed_literal(raw, span)?;
    let ExprKind::TypedLit { ty, bits } = kind else {
        return Ok(kind);
    };
    let folded = match ty {
        TypeWord::I8 => (bits as u8).wrapping_neg() as u64,
        TypeWord::Int | TypeWord::I32 => (bits as u32).wrapping_neg() as u64,
        TypeWord::I64 => (bits as u64).wrapping_neg(),
        TypeWord::Float => ((bits as u32) ^ 0x8000_0000) as u64,
        TypeWord::Double | TypeWord::F64 => bits ^ 0x8000_0000_0000_0000,
        TypeWord::U8 | TypeWord::Byte | TypeWord::Uint | TypeWord::U32 | TypeWord::U64 => {
            return Err(format!(
                "negative literal `-{raw}` is not representable in an unsigned type"
            ))
        }
        TypeWord::Bool | TypeWord::Str | TypeWord::StrOwned | TypeWord::Char | TypeWord::Void => {
            return Ok(kind)
        }
    };
    Ok(ExprKind::TypedLit { ty, bits: folded })
}

pub fn decode_typed_literal(raw: &str, span: Span) -> Result<ExprKind, String> {
    if let Some(res) = try_decode_decimal_literal(raw, false, span) {
        return res;
    }
    use TypeWord as TW;
    let (radix, rest) = if let Some(b) = raw.strip_prefix("0x") {
        (16u32, b)
    } else if let Some(b) = raw.strip_prefix("0b") {
        (2u32, b)
    } else {
        (10u32, raw)
    };
    let digit = |ch: char| match radix {
        16 => ch.is_ascii_hexdigit(),
        2 => ch == '0' || ch == '1',
        _ => ch.is_ascii_digit(),
    };
    let split = rest.find(|ch: char| !(digit(ch) || ch == '_' || ch == '.'));
    let (body, suffix) = match split {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, ""),
    };
    if body.is_empty() || !body.chars().any(digit) {
        return Err(format!("numeric literal `{raw}` carries no digits"));
    }
    let has_dot = body.contains('.');
    if has_dot && radix != 10 {
        return Err(format!("radix literal `{raw}` cannot carry a fraction"));
    }
    let clean: String = body.chars().filter(|c| *c != '_').collect();
    if has_dot {
        let word = match suffix {
            "f" | "f32" => TW::Float,
            "d" | "f64" => TW::Double,
            "" => TW::Float,
            other => return Err(format!("suffix `{other}` is not a float literal suffix")),
        };
        let bits = if matches!(word, TW::Double) {
            let v: f64 = clean
                .parse()
                .map_err(|_| format!("float literal `{raw}` is not a number"))?;
            if v.is_infinite() {
                return Err(format!("float literal `{raw}` overflows the f64 range"));
            }
            v.to_bits()
        } else {
            let v: f32 = clean
                .parse()
                .map_err(|_| format!("float literal `{raw}` is not a number"))?;
            if v.is_infinite() {
                return Err(format!("float literal `{raw}` overflows the f32 range"));
            }
            v.to_bits() as u64
        };
        return Ok(ExprKind::TypedLit { ty: word, bits });
    }
    let mag = u128::from_str_radix(&clean, radix)
        .map_err(|_| format!("integer literal `{raw}` is out of range"))?;
    let (word, bits) = match suffix {
        "" | "i" | "i32" => {
            if mag > i32::MAX as u128 {
                return Err(format!(
                    "integer literal `{raw}` is not representable as int (i32)"
                ));
            }
            (TW::Int, mag as u64)
        }
        "i8" => {
            if mag > i8::MAX as u128 {
                return Err(format!(
                    "integer literal `{raw}` is not representable as i8"
                ));
            }
            (TW::I8, mag as u8 as u64)
        }
        "u8" | "b" => {
            if mag > u8::MAX as u128 {
                return Err(format!(
                    "integer literal `{raw}` is not representable as u8"
                ));
            }
            (TW::U8, mag as u8 as u64)
        }
        "u" | "u32" => {
            if mag > u32::MAX as u128 {
                return Err(format!(
                    "integer literal `{raw}` is not representable as u32"
                ));
            }
            (TW::U32, mag as u32 as u64)
        }
        "i64" => {
            if mag > i64::MAX as u128 {
                return Err(format!(
                    "integer literal `{raw}` is not representable as i64"
                ));
            }
            (TW::I64, mag as u64)
        }
        "u64" => {
            if mag > u64::MAX as u128 {
                return Err(format!(
                    "integer literal `{raw}` is not representable as u64"
                ));
            }
            (TW::U64, mag as u64)
        }
        other => return Err(format!("suffix `{other}` is not an integer literal suffix")),
    };
    Ok(ExprKind::TypedLit { ty: word, bits })
}

pub fn project_int_literal(cx: &mut Wave2Cx<'_>, node: u32) -> Expr {
    if cx.profile.is_numeric() {
        if let Some(affix) = cx.child_of_kind(node, cx.k.tok_affix_num) {
            let raw = cx.spelling(affix);
            let neg = cx.child_of_kind(node, cx.k.tok_minus).is_some();
            let span = cx.span_of(node);
            return match decode_typed_literal_neg(&raw, neg, span) {
                Ok(kind) => Expr { kind, span },
                Err(msg) => {
                    cx.reject(span, move || {
                        Diagnostic::new(Stage::Text, "source.literal-range", msg.clone(), span)
                    });
                    Expr {
                        kind: ExprKind::IntLit(0),
                        span,
                    }
                }
            };
        }
    }
    let int_leaf = cx.child_of_kind(node, cx.k.tok_int_lit).expect("int digits");
    let neg = cx.child_of_kind(node, cx.k.tok_minus).is_some();
    let digits = cx.spelling(int_leaf);
    let mag: u128 = digits.parse().unwrap_or(u128::MAX);
    let span = cx.span_of(node);
    if neg {
        if mag > I32_MIN_MAG {
            let digits2 = digits.clone();
            cx.reject(span, move || {
                Diagnostic::new(
                    Stage::Text,
                    "source.literal-range",
                    format!(
                        "integer literal `-{}` is outside the signed 32-bit range of this source profile",
                        digits2
                    ),
                    span,
                )
            });
        }
        Expr {
            kind: ExprKind::IntLit((mag as i128 * -1) as i32),
            span,
        }
    } else {
        if mag > I32_MAX {
            let digits2 = digits.clone();
            cx.reject(span, move || {
                Diagnostic::new(
                    Stage::Text,
                    "source.literal-range",
                    format!(
                        "integer literal `{}` is outside the signed 32-bit range of this source profile",
                        digits2
                    ),
                    span,
                )
            });
        }
        Expr {
            kind: ExprKind::IntLit(mag as i32),
            span,
        }
    }
}
