//! Wave 2 compile-time expression & range projectors (mirrors `project.rs` L13016-13204).

use ace_source_ast::ast::{CtBinOp, CtExpr};
use ace_source_ast::diag::{Diagnostic, Span, Stage};
use ace_syntax_runtime::cst::FLAG_TRIVIA;

use super::Wave2Cx;

pub fn ct_expr(cx: &mut Wave2Cx<'_>, node: u32) -> CtExpr {
    if Some(cx.tree.kind(node)) == cx.k.in_ct_expr {
        let inner = cx
            .children(node)
            .into_iter()
            .find(|&c| cx.tree.child_count(c) > 0)
            .unwrap_or(node);
        return ct_expr_node(cx, inner);
    }
    ct_expr_node(cx, node)
}

pub fn ct_expr_node(cx: &mut Wave2Cx<'_>, node: u32) -> CtExpr {
    let kind = cx.tree.kind(node);
    let k = cx.k;
    let op = if kind == k.op_eq {
        Some(CtBinOp::Eq)
    } else if kind == k.op_ne {
        Some(CtBinOp::Ne)
    } else if kind == k.op_lt {
        Some(CtBinOp::Lt)
    } else if kind == k.op_le {
        Some(CtBinOp::Le)
    } else if kind == k.op_gt {
        Some(CtBinOp::Gt)
    } else if kind == k.op_ge {
        Some(CtBinOp::Ge)
    } else if kind == k.op_andand {
        Some(CtBinOp::And)
    } else if kind == k.op_oror {
        Some(CtBinOp::Or)
    } else {
        None
    };
    if let Some(op) = op {
        let kids: Vec<u32> = cx
            .children(node)
            .into_iter()
            .filter(|&c| cx.tree.node(c).flags & FLAG_TRIVIA == 0)
            .collect();
        if kids.len() < 2 {
            let span = cx.span_of(node);
            cx.reject(span, || {
                Diagnostic::new(
                    Stage::Text,
                    "source.cte.in-expr",
                    "a compile-time comparison needs exactly two operands",
                    span,
                )
            });
            return CtExpr::Int(0);
        }
        let lhs = ct_expr_node(cx, kids[0]);
        let rhs = ct_expr_node(cx, kids[kids.len() - 1]);
        let span = lhs.span().join(rhs.span());
        return CtExpr::Bin {
            op,
            lhs: Box::new(lhs),
            rhs: Box::new(rhs),
            span,
        };
    }
    let inner = if Some(kind) == k.in_ct_unary {
        cx.children(node)
            .into_iter()
            .find(|&c| cx.tree.node(c).flags & FLAG_TRIVIA == 0)
            .unwrap_or(node)
    } else {
        node
    };
    let ik = cx.tree.kind(inner);
    if ik == k.int_literal {
        let mut value = String::new();
        let mut stack = vec![inner];
        while let Some(c) = stack.pop() {
            if cx.tree.kind(c) == k.tok_minus {
                value.push('-');
            }
            if cx.tree.kind(c) == k.tok_int_lit {
                value.push_str(&cx.spelling(c));
            }
            for g in cx.children(c).into_iter().rev() {
                stack.push(g);
            }
        }
        return match value.parse::<i32>() {
            Ok(v) => CtExpr::Int(v),
            Err(_) => {
                let span = cx.span_of(inner);
                cx.reject(span, move || {
                    Diagnostic::new(
                        Stage::Text,
                        "source.cte.in-domain",
                        format!("`{value}` is outside the i32 compile-time domain"),
                        span,
                    )
                });
                CtExpr::Int(0)
            }
        };
    }
    if ik == k.tok_true {
        return CtExpr::Bool(true);
    }
    if ik == k.tok_false {
        return CtExpr::Bool(false);
    }
    if Some(ik) == k.ns_ref {
        let head = cx
            .field_child(inner, "head")
            .map(|h| cx.spelling(h))
            .unwrap_or_default();
        let member = cx.field_child(inner, "member").map(|m| cx.spelling(m));
        return CtExpr::Ref {
            head,
            member,
            span: cx.span_of(inner),
        };
    }
    let span = cx.span_of(inner);
    cx.reject(span, || {
        Diagnostic::new(
            Stage::Text,
            "source.cte.in-expr",
            "compile-time expressions accept int/bool literals and namespace names only",
            span,
        )
    });
    CtExpr::Int(0)
}

pub fn ct_range(cx: &mut Wave2Cx<'_>, iter: u32) -> (CtExpr, CtExpr) {
    if let Some(both) = cx.field_child(iter, "both") {
        if let Some(lit) = cx.field_child(both, "lit") {
            let text = cx.spelling(lit);
            let span = cx.span_of(lit);
            if let Some((a, b)) = text.split_once("..") {
                if !a.is_empty() && !b.is_empty() && !b.contains("..") {
                    let atom = |t: &str, off: usize| -> CtExpr {
                        match t.parse::<i32>() {
                            Ok(v) => CtExpr::Int(v),
                            Err(_) => CtExpr::Ref {
                                head: t.to_string(),
                                member: None,
                                span: Span {
                                    start: span.start + off,
                                    end: span.start + off + t.len(),
                                },
                            },
                        }
                    };
                    return (atom(a, 0), atom(b, a.len() + 2));
                }
            }
            cx.reject(span, move || {
                Diagnostic::new(
                    Stage::Text,
                    "source.cte.in-expr",
                    format!("`{text}` is not a compile-time range"),
                    span,
                )
            });
            return (CtExpr::Int(0), CtExpr::Int(0));
        }
    }
    let start = cx
        .field_child(iter, "start")
        .map(|n| ct_expr(cx, n))
        .unwrap_or(CtExpr::Int(0));
    let end = cx
        .field_child(iter, "end")
        .map(|n| ct_expr(cx, n))
        .unwrap_or(CtExpr::Int(0));
    (start, end)
}
