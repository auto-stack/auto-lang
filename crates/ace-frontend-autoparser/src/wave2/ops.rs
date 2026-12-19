//! Wave 2 operators, postfix decomposition, and node inspection helpers
//! (mirrors `project.rs` L14042-14051, L15165-15255, L16065-16255).

use ace_source_ast::ast::{BinOp, Ident, UnaryOp};
use ace_source_ast::diag::Span;
use ace_source_ast::profile::SourceProfile;
use ace_syntax_runtime::cst::FLAG_TRIVIA;
use ace_syntax_runtime::program::{KIND_CALL, KIND_POSTFIX, RULE_KIND_BASE};

use super::{Wave2Cx, Wave2Kinds};

pub fn unary_operator(cx: &Wave2Cx<'_>, node: u32) -> Option<(UnaryOp, Span)> {
    cx.child_of_kind(node, cx.k.tok_bang)
        .map(|token| (UnaryOp::Not, cx.span_of(token)))
        .or_else(|| {
            cx.child_of_kind(node, cx.k.tok_minus)
                .map(|token| (UnaryOp::Neg, cx.span_of(token)))
        })
}

pub fn is_op_token(k: &Wave2Kinds, kind: u32) -> bool {
    [
        k.op_plus,
        k.op_minus,
        k.op_star,
        k.op_slash,
        k.op_percent,
        k.op_lt,
        k.op_gt,
        k.op_le,
        k.op_ge,
        k.op_eq,
        k.op_ne,
        k.op_andand,
        k.op_oror,
    ]
    .contains(&kind)
        || k.op_amp == Some(kind)
        || k.op_vbar == Some(kind)
        || k.op_caret == Some(kind)
        || k.op_questionquestion == Some(kind)
}

pub fn op_of_token(k: &Wave2Kinds, kind: u32) -> BinOp {
    if kind == k.op_plus {
        BinOp::Add
    } else if kind == k.op_minus {
        BinOp::Sub
    } else if kind == k.op_star {
        BinOp::Mul
    } else if kind == k.op_slash {
        BinOp::Div
    } else if kind == k.op_percent {
        BinOp::Rem
    } else if kind == k.op_lt {
        BinOp::Lt
    } else if kind == k.op_gt {
        BinOp::Gt
    } else if kind == k.op_le {
        BinOp::Le
    } else if kind == k.op_ge {
        BinOp::Ge
    } else if kind == k.op_eq {
        BinOp::Eq
    } else if kind == k.op_ne {
        BinOp::Ne
    } else if kind == k.op_andand {
        BinOp::And
    } else if kind == k.op_oror {
        BinOp::Or
    } else if k.op_amp == Some(kind) {
        BinOp::BitAnd
    } else if k.op_vbar == Some(kind) {
        BinOp::BitOr
    } else if k.op_caret == Some(kind) {
        BinOp::BitXor
    } else if k.op_questionquestion == Some(kind) {
        BinOp::NullCoalesce
    } else {
        BinOp::Or
    }
}

pub fn split_postfix(cx: &Wave2Cx<'_>, node: u32) -> (u32, Vec<u32>) {
    if cx.expression_kind(node) == KIND_POSTFIX {
        let kids = cx.children(node);
        let base = *kids.first().expect("postfix wrap operand");
        let mut steps: Vec<u32> = Vec::new();
        if let Some(&tail) = kids.get(1) {
            let step_kind = cx.k.postfix_step.unwrap_or(u32::MAX);
            for c in cx.children(tail) {
                if cx.expression_kind(c) == step_kind {
                    steps.push(c);
                }
            }
        }
        return (base, steps);
    }
    let mut base = None;
    let mut steps: Vec<u32> = Vec::new();
    for c in cx.children(node) {
        let k = cx.expression_kind(c);
        if k == cx.k.atom_expr && base.is_none() {
            base = Some(c);
        } else if k == cx.k.postfix_step.unwrap_or(u32::MAX) {
            steps.push(c);
        }
    }
    (base.expect("postfix base"), steps)
}

pub fn step_member(cx: &Wave2Cx<'_>, step: u32) -> Option<u32> {
    cx.children(step).into_iter().find(|&m| {
        let mk = cx.tree.kind(m);
        mk == cx.k.tok_ident
            || mk == cx.k.tok_mut
            || mk == cx.k.tok_r_move
            || mk == cx.k.tok_r_view
            || cx.k.tok_r_nil.is_some_and(|n| mk == n)
            || mk == cx.k.tok_r_spawn
            || ((cx.profile.is_auto_language() || cx.profile == SourceProfile::AgePackage)
                && mk == cx.k.tok_r_ext)
            || (cx.profile == SourceProfile::AgePackage
                && (mk == cx.k.tok_r_link
                    || mk == cx.k.tok_r_task
                    || mk == cx.k.tok_r_ext
                    || mk == cx.k.tok_r_has))
            || ((cx.profile.is_age_family() || cx.age_face) && mk == cx.k.tok_type_kw)
            || (cx.profile.is_auto_language() && mk == cx.k.tok_r_go)
            || (cx.profile.is_auto_language()
                && ([cx.k.tok_int_lit, cx.k.tok_true, cx.k.tok_false].contains(&mk)
                    || cx.k.tok_double_kw == Some(mk)))
    })
}

pub fn step_is_index(cx: &Wave2Cx<'_>, step: u32) -> bool {
    cx.field_child(step, "py_slice").is_some()
        || cx
            .children(step)
            .into_iter()
            .any(|c| cx.tree.kind(c) == cx.k.tok_lbracket)
}

pub fn step_is_dotquestion(cx: &Wave2Cx<'_>, step: u32) -> bool {
    cx.k.tok_dotquestion.is_some_and(|dq| {
        cx.children(step)
            .into_iter()
            .any(|c| cx.tree.kind(c) == dq)
    })
}

pub fn callee_base_leading_dot(cx: &Wave2Cx<'_>, callee_n: u32) -> bool {
    let mut n = callee_n;
    for _ in 0..10 {
        let kind = cx.expression_kind(n);
        if kind == cx.k.postfix_expr || kind == KIND_POSTFIX {
            let (base, steps) = split_postfix(cx, n);
            if !steps.is_empty() {
                return false;
            }
            n = base;
            continue;
        }
        if kind == KIND_CALL {
            match cx
                .children(n)
                .into_iter()
                .find(|&c| cx.expression_kind(c) != cx.k.args)
            {
                Some(c) => {
                    n = c;
                    continue;
                }
                None => return false,
            }
        }
        if kind == cx.k.atom_expr {
            return cx
                .child_of_kind(n, cx.k.leading_dot.unwrap_or(u32::MAX))
                .is_some();
        }
        match cx
            .children(n)
            .into_iter()
            .find(|&c| cx.tree.child_count(c) > 0)
        {
            Some(c) => n = c,
            None => return false,
        }
    }
    false
}

pub fn first_ident_opt(cx: &Wave2Cx<'_>, node: u32) -> Option<Ident> {
    let mut stack = vec![node];
    while let Some(n) = stack.pop() {
        if cx
            .p
            .rules
            .iter()
            .position(|r| r.name == "qualified-name")
            .is_some_and(|r| cx.tree.kind(n) == RULE_KIND_BASE + r as u32)
        {
            let a = cx.field_child(n, "module")?;
            let b = cx.field_child(n, "member")?;
            return Some(Ident {
                name: format!("{}.{}", cx.spelling(a), cx.spelling(b)),
                span: cx.span_of(a).join(cx.span_of(b)),
            });
        }
        if cx.tree.kind(n) == cx.k.tok_ident {
            let span = cx.span_of(n);
            let name = cx.spelling(n);
            return Some(Ident { name, span });
        }
        let kids = cx.children(n);
        for c in kids.into_iter().rev() {
            stack.push(c);
        }
    }
    None
}

pub fn describe_node(cx: &Wave2Cx<'_>, node: u32) -> String {
    let mut n = node;
    loop {
        if cx.tree.node(n).child_count == 0 {
            break;
        }
        let kids = cx.children(n);
        match kids
            .iter()
            .find(|&&c| cx.tree.node(c).flags & FLAG_TRIVIA == 0)
        {
            Some(&c) => n = c,
            None => break,
        }
    }
    let kind = cx.tree.kind(n);
    let text = cx.spelling(n);
    if kind == cx.k.tok_ident {
        format!("`{}`", text)
    } else if kind == cx.k.tok_int_lit {
        "integer literal".to_string()
    } else if kind == cx.k.tok_str_lit {
        "string literal".to_string()
    } else if kind == cx.k.tok_char_lit {
        "char literal".to_string()
    } else if kind == cx.k.tok_affix_num {
        "suffixed/radix/float numeric literal".to_string()
    } else if kind == cx.k.tok_block_open {
        "block comment".to_string()
    } else {
        format!("`{}`", text)
    }
}
