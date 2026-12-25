//! Wave 1 declaration & signature projectors (mirrors `project.rs` lines
//! 9722-9825, 10206-10235, 10420-10571, 12123-12140, 12302-12363).

use ace_source_ast::ast::{
    BinOp, Block, ConformRef, Expr, FnItem, Ident, Param, ParamMode, Receiver, TypeAnn,
    TypeParamDecl, TypeParamKind, TypeRef,
};
use ace_source_ast::diag::{Diagnostic, Stage};
use ace_source_ast::profile::SourceProfile;

use super::types::{classify_ty_arg, classify_word};
use super::Wave1Cx;

pub fn project_type_param_decls(cx: &mut Wave1Cx<'_>, node: Option<u32>) -> Vec<TypeParamDecl> {
    let mut out = Vec::new();
    let Some(n) = node else { return out };
    let Some(tp_kind) = cx.k.type_param else {
        return out;
    };
    for tp in cx.collect_seq(n, tp_kind, cx.k.type_param_tail) {
        let leaf = cx.field_child(tp, "name").expect("type param name");
        let name = cx.ident_of(leaf);
        let mut kind = TypeParamKind::Type;
        if let Some(cst_n) = cx.field_child(tp, "const_kw") {
            let span = cx.span_of(cst_n);
            if !cx.instances_face {
                cx.reject(span, || {
                    Diagnostic::new(
                        Stage::Text,
                        "source.instances-unsupported",
                        "const (value) type parameters require the instances capability",
                        span,
                    )
                });
            } else if let Some(ty_node) = cx.field_child(tp, "ty") {
                let leaf = cx.field_child(ty_node, "word").unwrap_or(ty_node);
                let spelled = cx.spelling(leaf);
                if spelled != "u32" {
                    let tsp = cx.span_of(leaf);
                    let n_clone = name.name.clone();
                    cx.reject(tsp, move || {
                        Diagnostic::new(
                            Stage::Text,
                            "source.instances-unsupported",
                            format!(
                                "const parameter `{}` declares type `{}`; only `u32` is supported",
                                n_clone, spelled
                            ),
                            tsp,
                        )
                    });
                }
            }
            kind = TypeParamKind::Const;
        }
        let bound = cx
            .field_child(tp, "constraint")
            .and_then(|c| cx.field_child(c, "bound"))
            .map(|b| cx.ident_of(b));
        if out.iter().any(|p: &TypeParamDecl| p.name.name == name.name) {
            let span = name.span;
            let n_clone = name.name.clone();
            cx.reject(span, move || {
                Diagnostic::new(
                    Stage::Text,
                    "source.duplicate",
                    format!("duplicate type parameter `{}`", n_clone),
                    span,
                )
            });
        }
        out.push(TypeParamDecl { name, bound, kind });
    }
    out
}

pub fn merge_attribute_params(
    cx: &mut Wave1Cx<'_>,
    mut declared: Vec<TypeParamDecl>,
    attribute_params: Vec<TypeParamDecl>,
) -> Vec<TypeParamDecl> {
    for param in attribute_params {
        let existing = declared.iter_mut().find(|ty| ty.name.name == param.name.name);
        match existing {
            None => declared.push(param),
            Some(existing) if existing.kind == TypeParamKind::Type && existing.bound.is_none() => {
                existing.bound = param.bound;
            }
            Some(_) => {
                let span = param.name.span;
                let p_name = param.name.name.clone();
                cx.reject(span, move || {
                    Diagnostic::new(
                        Stage::Bind,
                        "source.attribute-duplicate",
                        format!(
                            "duplicate constraint or conflicting declaration for `{}`",
                            p_name
                        ),
                        span,
                    )
                });
            }
        }
    }
    declared
}

pub fn project_specs(cx: &mut Wave1Cx<'_>, node: Option<u32>) -> Vec<ConformRef> {
    let mut out = Vec::new();
    let Some(n) = node else { return out };
    if let Some(head) = cx.field_child(n, "head") {
        out.push(project_conform_ref(cx, head));
    }
    let tail_kind = cx.k.as_spec_tail.unwrap_or(u32::MAX);
    for c in cx.children(n) {
        if cx.tree.kind(c) == tail_kind {
            if let Some(leaf) = cx.field_child(c, "head") {
                out.push(project_conform_ref(cx, leaf));
            }
        }
    }
    out
}

fn project_conform_ref(cx: &mut Wave1Cx<'_>, node: u32) -> ConformRef {
    let spec_node = cx.field_child(node, "spec").expect("spec name");
    let name = cx.ident_of(spec_node);
    let mut args: Vec<TypeAnn> = Vec::new();
    let mut assoc: Vec<(Ident, TypeAnn)> = Vec::new();
    let spec_args_kind = cx.k.spec_args.unwrap_or(u32::MAX);
    let args_node = cx
        .child_of_kind(node, spec_args_kind)
        .and_then(|sa| cx.field_child(sa, "args"));
    if let Some(an) = args_node {
        for a in cx.collect_seq(an, cx.k.spec_arg.unwrap_or(u32::MAX), cx.k.spec_arg_tail) {
            let ty_node = cx.field_child(a, "ty").expect("spec argument");
            let ty = classify_ty_arg(cx, ty_node);
            let Some(bind) = cx.field_child(a, "assoc") else {
                args.push(ty);
                continue;
            };
            let TypeRef::Record(key) = ty.kind else {
                let sp = ty.span;
                cx.reject(sp, move || {
                    Diagnostic::new(
                        Stage::Text,
                        "source.unsupported",
                        "an associated-type binding requires a bare name on the left of `=`",
                        sp,
                    )
                });
                continue;
            };
            let bound_node = cx.field_child(bind, "ty").expect("assoc binding type");
            let bound = classify_ty_arg(cx, bound_node);
            assoc.push((key, bound));
        }
    }
    ConformRef { name, args, assoc }
}

pub fn is_type_alias(cx: &Wave1Cx<'_>, node: u32) -> bool {
    cx.field_child(node, "tail")
        .and_then(|t| cx.field_child(t, "alias"))
        .is_some()
}

pub fn project_type_alias(cx: &mut Wave1Cx<'_>, node: u32) -> (Ident, TypeAnn) {
    let name_leaf = cx.field_child(node, "name").expect("alias name");
    let name = cx.ident_of(name_leaf);
    let target_node = cx
        .field_child(node, "tail")
        .and_then(|t| cx.field_child(t, "alias"))
        .expect("alias target");
    let target = classify_word(cx, target_node, false, false);
    (name, target)
}

pub fn refuse_reserved_operator_name(cx: &mut Wave1Cx<'_>, id: &Ident) {
    if !cx.profile.is_auto_language() || !id.name.starts_with("__operator_") {
        return;
    }
    let span = id.span;
    cx.reject(span, || {
        Diagnostic::new(
            Stage::Text,
            "source.operator-method",
            "names starting with `__operator_` belong to operator methods (write `fn `+`(rhs T) R` in an `ext` block)",
            span,
        )
    });
}

pub fn fn_name_of(cx: &mut Wave1Cx<'_>, leaf: u32) -> Ident {
    if Some(cx.tree.kind(leaf)) != cx.k.tok_op_name {
        let id = cx.ident_of(leaf);
        refuse_reserved_operator_name(cx, &id);
        return id;
    }
    let spelling = cx.spelling(leaf);
    let symbol = spelling.trim_matches('`').to_string();
    let span = cx.span_of(leaf);
    let operator = match symbol.as_str() {
        "+" => Some(BinOp::Add),
        "-" => Some(BinOp::Sub),
        "*" => Some(BinOp::Mul),
        "/" => Some(BinOp::Div),
        "%" => Some(BinOp::Rem),
        "==" => Some(BinOp::Eq),
        "!=" => Some(BinOp::Ne),
        "<" => Some(BinOp::Lt),
        "<=" => Some(BinOp::Le),
        ">" => Some(BinOp::Gt),
        ">=" => Some(BinOp::Ge),
        _ => None,
    };
    let Some(operator) = operator else {
        cx.reject(span, || {
            Diagnostic::new(
                Stage::Text,
                "source.operator-method",
                "`+`, `-`, `*`, `/`, `%`, `==`, `!=`, `<`, `<=`, `>`, `>=` are the only operator method names",
                span,
            )
        });
        return Ident {
            name: "__operator_invalid".into(),
            span,
        };
    };
    Ident {
        name: operator.method_stem().expect("operator stem").to_string(),
        span,
    }
}

pub fn project_params(
    cx: &mut Wave1Cx<'_>,
    params_node: Option<u32>,
    expr_cb: &mut dyn FnMut(u32, &mut Vec<(u64, Diagnostic)>) -> Expr,
) -> Vec<Param> {
    let mut out = Vec::new();
    let Some(pn) = params_node else { return out };
    let direct = cx.collect_seq(pn, cx.k.param, cx.k.param_tail);
    for param_n in direct {
        let name_leaf = cx.field_child(param_n, "name").expect("param name");
        let name = cx.ident_of(name_leaf);
        let mode_leaf = cx.field_child(param_n, "mode");
        let mode = match mode_leaf.map(|m| cx.tree.kind(m)) {
            Some(mk) if mk == cx.k.tok_r_move => {
                if !(cx.profile.is_text() || cx.profile.is_closures()) {
                    let mspan = cx.span_of(mode_leaf.unwrap());
                    cx.reject(mspan, || {
                        Diagnostic::new(
                            Stage::Text,
                            "source.unsupported",
                            "keyword `move` cannot be used as a name",
                            mspan,
                        )
                    });
                }
                ParamMode::Move
            }
            Some(mk) if mk == cx.k.tok_mut => {
                if !cx.profile.is_text() && !cx.profile.is_record() {
                    let mspan = cx.span_of(mode_leaf.unwrap());
                    cx.reject(mspan, || {
                        Diagnostic::new(
                            Stage::Text,
                            "source.unsupported",
                            "keyword `mut` cannot be used as a name",
                            mspan,
                        )
                    });
                }
                ParamMode::Mut
            }
            _ => ParamMode::Default,
        };
        let ty = match cx.field_child(param_n, "ty") {
            Some(ty_n) => classify_word(cx, ty_n, false, true),
            None if cx.age_face || cx.profile == SourceProfile::AgePackage => {
                let span = name.span;
                TypeAnn {
                    kind: TypeRef::Record(Ident {
                        name: "Val".to_string(),
                        span,
                    }),
                    span,
                }
            }
            None => {
                let span = name.span;
                TypeAnn {
                    kind: TypeRef::Inferred,
                    span,
                }
            }
        };
        let default = cx
            .field_child(param_n, "default")
            .and_then(|d| cx.field_child(d, "value"))
            .map(|v| Box::new(expr_cb(v, &mut cx.diags)));
        let span = match mode_leaf {
            Some(m) => cx.span_of(m).join(ty.span),
            None => name.span.join(ty.span),
        };
        out.push(Param {
            span,
            name,
            ty,
            mode,
            default,
        });
    }
    out
}

pub fn project_fn_proto(
    cx: &mut Wave1Cx<'_>,
    node: u32,
    owner: Option<Ident>,
    receiver: Receiver,
    expr_cb: &mut dyn FnMut(u32, &mut Vec<(u64, Diagnostic)>) -> Expr,
) -> FnItem {
    let name_leaf = cx.field_child(node, "name").expect("proto fn name");
    let name = cx.ident_of(name_leaf);
    refuse_reserved_operator_name(cx, &name);
    let params = project_params(cx, cx.field_child(node, "params"), expr_cb);
    let ret = match cx.field_child(node, "ty") {
        Some(ty_n) => classify_word(cx, ty_n, true, false),
        None => {
            let span = name.span;
            cx.reject(span, || {
                Diagnostic::new(
                    Stage::Text,
                    "source.unsupported",
                    "a prototype declaration requires a return type annotation (`fn test() int;`)",
                    span,
                )
            });
            TypeAnn {
                kind: TypeRef::Inferred,
                span,
            }
        }
    };
    let span = cx.span_of(node);
    FnItem {
        name,
        type_params: Vec::new(),
        params,
        ret,
        body: Block {
            stmts: Vec::new(),
            span,
        },
        span,
        receiver,
        owner,
        script: false,
        proto: true,
        test_attribute: None,
    }
}
