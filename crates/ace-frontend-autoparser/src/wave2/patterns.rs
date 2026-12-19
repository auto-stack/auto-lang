//! Wave 2 aggregate match pattern projector (mirrors `project.rs` L16282-16401).

use ace_source_ast::ast::{Ident, MatchPattern};
use ace_source_ast::diag::{Diagnostic, Stage};

use super::literals::{decode_str_value, I32_MAX, I32_MIN_MAG};
use super::Wave2Cx;

pub fn project_agg_pat(cx: &mut Wave2Cx<'_>, pat_n: u32) -> MatchPattern {
    let k = cx.k;
    for c in cx.children(pat_n) {
        let ck = cx.tree.kind(c);
        if ck == k.tok_else {
            return MatchPattern::Else;
        }
        if ck == k.tok_true {
            return MatchPattern::BoolLit(true);
        }
        if ck == k.tok_false {
            return MatchPattern::BoolLit(false);
        }
    }
    if let Some(lit_leaf) = cx.field_child(pat_n, "lit") {
        let neg = cx.child_of_kind(pat_n, k.tok_minus).is_some();
        let digits = cx.spelling(lit_leaf);
        let mag: u128 = digits.parse().unwrap_or(u128::MAX);
        let span = cx.span_of(pat_n);
        if neg {
            if mag > I32_MIN_MAG {
                let d2 = digits.clone();
                cx.reject(span, move || {
                    Diagnostic::new(
                        Stage::Text,
                        "source.literal-range",
                        format!("integer pattern `-{}` exceeds signed 32-bit range", d2),
                        span,
                    )
                });
            }
            return MatchPattern::IntLit((mag as i128 * -1) as i32);
        }
        if mag > I32_MAX {
            let d2 = digits.clone();
            cx.reject(span, move || {
                Diagnostic::new(
                    Stage::Text,
                    "source.literal-range",
                    format!("integer pattern `{}` exceeds signed 32-bit range", d2),
                    span,
                )
            });
        }
        return MatchPattern::IntLit(mag as i32);
    }
    if let Some(str_leaf) = cx.field_child(pat_n, "str_lit") {
        let raw = cx.spelling(str_leaf);
        let inner = raw
            .strip_prefix('"')
            .and_then(|s| s.strip_suffix('"'))
            .unwrap_or(raw.as_str());
        return MatchPattern::StrLit(decode_str_value(inner.as_bytes()));
    }
    let qual = cx.field_child(pat_n, "qual").and_then(|q| {
        let head = cx.field_child(q, "qual").map(|leaf| cx.ident_of(leaf))?;
        if let Some(sub) = cx
            .field_child(q, "sub")
            .and_then(|s| cx.field_child(s, "sub"))
            .map(|leaf| cx.ident_of(leaf))
        {
            Some(Ident {
                name: format!("{}.{}", head.name, sub.name),
                span: head.span.join(sub.span),
            })
        } else {
            Some(head)
        }
    });
    let pat_leaf = cx.field_child(pat_n, "pattern").expect("agg arm pattern");
    let name = cx.ident_of(pat_leaf);
    if name.name == "_" && qual.is_none() {
        return MatchPattern::Else;
    }
    let mut bindings: Vec<Ident> = cx
        .field_child(pat_n, "payload")
        .and_then(|b| cx.field_child(b, "binding"))
        .map(|b| cx.ident_of(b))
        .into_iter()
        .collect();
    if let Some(payload_n) = cx.field_child(pat_n, "payload") {
        let tail_kind = cx.k.arm_binding_tail.unwrap_or(u32::MAX);
        let mut tails: Vec<u32> = cx
            .children(payload_n)
            .into_iter()
            .filter(|&c| cx.tree.kind(c) == tail_kind)
            .collect();
        tails.sort_by_key(|&n| cx.tree.abs_range(n).0);
        let ident_kind = cx.k.tok_ident;
        for t in tails {
            if let Some(leaf) = cx
                .children(t)
                .into_iter()
                .find(|&c| cx.tree.kind(c) == ident_kind)
            {
                bindings.push(cx.ident_of(leaf));
            }
        }
    }
    MatchPattern::Variant {
        qual,
        name,
        bindings,
    }
}
