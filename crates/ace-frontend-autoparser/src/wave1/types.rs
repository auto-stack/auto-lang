//! Wave 1 type-annotation projector (mirrors `project.rs` lines 10576-10840 & 11848-11986).

use ace_source_ast::ast::{Ident, TypeAnn, TypeRef, TypeWord};
use ace_source_ast::diag::{Diagnostic, Span, Stage, SurfaceFact};

use super::Wave1Cx;

pub fn unsupported_ty(word: &str, span: Span) -> Diagnostic {
    Diagnostic::new(
        Stage::Text,
        "source.unsupported",
        format!("type `{}` is not part of this source profile", word),
        span,
    )
    .tagged(SurfaceFact::ProfileSurface)
}

pub fn project_type_word_at(
    cx: &mut Wave1Cx<'_>,
    node: u32,
    ret_pos: bool,
    param_pos: bool,
    stored: bool,
) -> TypeAnn {
    classify_word_at(cx, node, ret_pos, param_pos, stored)
}

pub fn project_type_arg(cx: &mut Wave1Cx<'_>, node: u32) -> TypeAnn {
    classify_ty_arg(cx, node)
}

pub fn classify_word(cx: &mut Wave1Cx<'_>, node: u32, ret_pos: bool, param_pos: bool) -> TypeAnn {
    classify_word_at(cx, node, ret_pos, param_pos, false)
}

pub fn classify_storage_word(cx: &mut Wave1Cx<'_>, node: u32) -> TypeAnn {
    classify_word_at(cx, node, false, false, true)
}

pub fn classify_word_at(
    cx: &mut Wave1Cx<'_>,
    node: u32,
    ret_pos: bool,
    param_pos: bool,
    stored: bool,
) -> TypeAnn {
    if let Some(tt) = cx.field_child(node, "tuple") {
        let span = cx.span_of(tt);
        let mut args: Vec<TypeAnn> = Vec::new();
        if let Some(head) = cx.field_child(tt, "head") {
            let hw = cx.child_of_kind(head, cx.k.ann_ty).unwrap_or(head);
            args.push(classify_storage_word(cx, hw));
        }
        let tail_kind = cx.k.tuple_ty_tail.unwrap_or(u32::MAX);
        let mut tails: Vec<u32> = cx
            .children(tt)
            .into_iter()
            .filter(|&c| cx.tree.kind(c) == tail_kind)
            .collect();
        tails.sort_by_key(|&n| cx.tree.abs_range(n).0);
        for t in tails {
            if let Some(a) = cx
                .children(t)
                .into_iter()
                .find(|&c| cx.tree.kind(c) == cx.k.ann_ty)
            {
                args.push(classify_storage_word(cx, a));
            }
        }
        let _ = ret_pos;
        return TypeAnn {
            kind: TypeRef::Tuple(args),
            span,
        };
    }
    if let Some(ft) = cx.field_child(node, "fn") {
        return project_fn_type(cx, ft);
    }
    if let Some(t) = cx.field_child(node, "tilde") {
        return project_tilde_ty(cx, t);
    }
    if let Some(e) = cx.field_child(node, "err") {
        return project_err_ty(cx, e);
    }
    if let Some(g) = cx.field_child(node, "generic") {
        return project_generic_ty(cx, g);
    }
    if let Some(f) = cx.field_child(node, "fixed") {
        let span = cx.span_of(f);
        let len = cx
            .field_child(f, "len")
            .and_then(|n| cx.spelling(n).trim().parse::<u32>().ok())
            .unwrap_or(u32::MAX);
        let elem_node = cx.field_child(f, "elem").unwrap_or(f);
        let mut elem = classify_storage_word(cx, elem_node);
        if matches!(elem.kind, TypeRef::Builtin(TypeWord::Str)) {
            elem.kind = TypeRef::Builtin(TypeWord::StrOwned);
        }
        return TypeAnn {
            kind: TypeRef::FixedArr {
                len,
                elem: Box::new(elem),
            },
            span,
        };
    }
    if let Some(l) = cx.field_child(node, "list") {
        let span = cx.span_of(l);
        let elem_node = cx.field_child(l, "elem").unwrap_or(l);
        let mut elem = classify_storage_word(cx, elem_node);
        if matches!(elem.kind, TypeRef::Builtin(TypeWord::Str)) {
            elem.kind = TypeRef::Builtin(TypeWord::StrOwned);
        }
        return TypeAnn {
            kind: TypeRef::Generic {
                name: Ident {
                    name: "List".to_string(),
                    span,
                },
                args: vec![elem],
            },
            span,
        };
    }
    if let Some(o) = cx.field_child(node, "optional") {
        return project_optional_ty(cx, o);
    }
    if let Some(qt) = cx.field_child(node, "qual_ty") {
        let span = cx.span_of(qt);
        let head_leaf = cx.field_child(qt, "head").expect("qual_ty head");
        let mut dotted = cx.spelling(head_leaf);
        let mut seg_nodes: Vec<u32> = cx
            .children(qt)
            .into_iter()
            .filter(|&c| cx.field_child(c, "seg").is_some())
            .collect();
        seg_nodes.sort_by_key(|&n| cx.tree.abs_range(n).0);
        for seg in seg_nodes {
            if let Some(leaf) = cx.field_child(seg, "seg") {
                dotted.push('.');
                dotted.push_str(&cx.spelling(leaf));
            }
        }
        return TypeAnn {
            kind: TypeRef::Record(Ident { name: dotted, span }),
            span,
        };
    }
    let word_leaf = cx
        .children(node)
        .into_iter()
        .find(|&c| {
            let k = cx.tree.kind(c);
            k == cx.k.tok_int_kw
                || k == cx.k.tok_i32
                || k == cx.k.tok_bool
                || k == cx.k.tok_ident
                || cx.k.tok_i8_kw == Some(k)
                || cx.k.tok_u8_kw == Some(k)
                || cx.k.tok_byte_kw == Some(k)
                || cx.k.tok_uint_kw == Some(k)
                || cx.k.tok_u32_kw == Some(k)
                || cx.k.tok_i64_kw == Some(k)
                || cx.k.tok_u64_kw == Some(k)
                || cx.k.tok_float_kw == Some(k)
                || cx.k.tok_f32_kw == Some(k)
                || cx.k.tok_double_kw == Some(k)
                || cx.k.tok_f64_kw == Some(k)
        })
        .expect("type word leaf");
    let span = cx.span_of(word_leaf);
    let int = |tw: TypeWord| TypeAnn {
        kind: TypeRef::Builtin(tw),
        span,
    };
    match cx.tree.kind(word_leaf) {
        x if x == cx.k.tok_int_kw => return int(TypeWord::Int),
        x if x == cx.k.tok_i32 => return int(TypeWord::I32),
        x if x == cx.k.tok_bool => return int(TypeWord::Bool),
        x if cx.k.tok_i8_kw == Some(x) => return int(TypeWord::I8),
        x if cx.k.tok_u8_kw == Some(x) => return int(TypeWord::U8),
        x if cx.k.tok_byte_kw == Some(x) => return int(TypeWord::Byte),
        x if cx.k.tok_uint_kw == Some(x) => return int(TypeWord::Uint),
        x if cx.k.tok_u32_kw == Some(x) => return int(TypeWord::U32),
        x if cx.k.tok_i64_kw == Some(x) => return int(TypeWord::I64),
        x if cx.k.tok_u64_kw == Some(x) => return int(TypeWord::U64),
        x if cx.k.tok_float_kw == Some(x) || cx.k.tok_f32_kw == Some(x) => {
            return int(TypeWord::Float)
        }
        x if cx.k.tok_double_kw == Some(x) => return int(TypeWord::Double),
        x if cx.k.tok_f64_kw == Some(x) => return int(TypeWord::F64),
        _ => {}
    }
    let word = cx.spelling(word_leaf);
    if cx.age_face {
        match word.as_str() {
            "u64" => return int(TypeWord::U64),
            "i64" => return int(TypeWord::I64),
            _ => {}
        }
    }
    if cx.ty_params.iter().any(|t| t == &word) {
        return TypeAnn {
            kind: TypeRef::TyVar(Ident { name: word, span }),
            span,
        };
    }
    let is_text = cx.profile.is_text();
    if cx.profile.is_collections() {
        match word.as_str() {
            "str" if ret_pos && cx.profile.is_auto_language() => return int(TypeWord::Str),
            "str" if param_pos && cx.profile.is_aggregates() => return int(TypeWord::Str),
            "str" if stored && cx.profile.is_auto_language() => return int(TypeWord::Str),
            "Str" => return int(TypeWord::StrOwned),
            "char" if cx.profile.is_closures() => return int(TypeWord::Char),
            "str" | "char" => {
                let w = word.clone();
                cx.reject(span, move || unsupported_ty(&w, span));
                return int(TypeWord::Int);
            }
            _ => {}
        }
    }
    let admits_str = is_text;
    if admits_str && matches!(word.as_str(), "str" | "Str" | "char") {
        let tw = match word.as_str() {
            "str" => TypeWord::Str,
            "Str" => TypeWord::StrOwned,
            _ => TypeWord::Char,
        };
        return int(tw);
    }
    if !ret_pos
        && !admits_str
        && !cx.profile.is_collections()
        && matches!(word.as_str(), "str" | "Str" | "char")
    {
        cx.reject(span, move || unsupported_ty(&word, span));
        return int(TypeWord::Int);
    }
    if (cx.profile.is_entry_unit() || cx.profile.is_auto_language()) && word == "void" {
        return int(TypeWord::Void);
    }
    if cx.profile.is_record() {
        return TypeAnn {
            kind: TypeRef::Record(Ident { name: word, span }),
            span,
        };
    }
    cx.reject(span, move || unsupported_ty(&word, span));
    int(TypeWord::Int)
}

pub fn project_generic_ty(cx: &mut Wave1Cx<'_>, node: u32) -> TypeAnn {
    let name_leaf = cx.field_child(node, "name").expect("generic type name");
    let name = cx.ident_of(name_leaf);
    let mut args = Vec::new();
    if let Some(an) = cx.field_child(node, "args") {
        for a in cx.collect_seq(an, cx.k.type_arg.unwrap_or(u32::MAX), cx.k.type_arg_tail) {
            let arg = if matches!(name.name.as_str(), "List" | "Iter")
                && cx.profile.is_auto_language()
            {
                classify_word(cx, a, false, true)
            } else {
                classify_ty_arg(cx, a)
            };
            args.push(arg);
        }
    }
    TypeAnn {
        span: cx.span_of(node),
        kind: TypeRef::Generic { name, args },
    }
}

pub fn project_optional_ty(cx: &mut Wave1Cx<'_>, node: u32) -> TypeAnn {
    let inner = match cx.field_child(node, "inner") {
        Some(i) => classify_storage_word(cx, i),
        None => classify_word(cx, node, false, false),
    };
    TypeAnn {
        span: cx.span_of(node),
        kind: TypeRef::Optional(Box::new(inner)),
    }
}

pub fn project_tilde_ty(cx: &mut Wave1Cx<'_>, node: u32) -> TypeAnn {
    if let Some(inner) = cx.field_child(node, "inner") {
        let span = cx.span_of(node);
        return TypeAnn {
            kind: TypeRef::Generic {
                name: Ident {
                    name: "Future".into(),
                    span,
                },
                args: vec![classify_storage_word(cx, inner)],
            },
            span,
        };
    }
    let g = cx.field_child(node, "generic").expect("tilde generic");
    let inner = match project_generic_ty(cx, g) {
        TypeAnn {
            kind: TypeRef::Generic { name, mut args },
            ..
        } if name.name == "Iter" && args.len() == 1 => args.remove(0),
        other if cx.profile.is_auto_language() => {
            let span = cx.span_of(node);
            return TypeAnn {
                kind: TypeRef::Generic {
                    name: Ident {
                        name: "Future".into(),
                        span,
                    },
                    args: vec![other],
                },
                span,
            };
        }
        other => other,
    };
    TypeAnn {
        span: cx.span_of(node),
        kind: TypeRef::Stream(Box::new(inner)),
    }
}

pub fn project_err_ty(cx: &mut Wave1Cx<'_>, node: u32) -> TypeAnn {
    let inner = match cx.field_child(node, "inner") {
        Some(i) => classify_storage_word(cx, i),
        None => classify_storage_word(cx, node),
    };
    TypeAnn {
        span: cx.span_of(node),
        kind: TypeRef::ResultBang(Box::new(inner)),
    }
}

pub fn classify_ty_arg(cx: &mut Wave1Cx<'_>, n: u32) -> TypeAnn {
    if let Some(g) = cx.field_child(n, "generic") {
        return project_generic_ty(cx, g);
    }
    if let Some(o) = cx.field_child(n, "optional") {
        return project_optional_ty(cx, o);
    }
    classify_storage_word(cx, n)
}

pub fn project_fn_type(cx: &mut Wave1Cx<'_>, node: u32) -> TypeAnn {
    let span = cx.span_of(node);
    let mut params = Vec::new();
    if let Some(pn) = cx.field_child(node, "params") {
        let plist: Vec<u32> = cx.collect_seq(
            pn,
            cx.k.fn_type_param.unwrap_or(u32::MAX),
            cx.k.fn_type_param_tail,
        );
        for p in plist {
            params.push(classify_word(cx, p, false, false));
        }
    }
    let result = match cx.field_child(node, "result") {
        Some(res) => classify_word(cx, res, true, false),
        None => classify_word(cx, node, true, false),
    };
    TypeAnn {
        span,
        kind: TypeRef::Function {
            params,
            result: Box::new(result),
        },
    }
}
