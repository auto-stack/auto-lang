//! Fail-closed shadow-diff comparator between handwritten `project.rs` and
//! AOT-generated `ace-frontend-autoparser` (PLAN-017).
//!
//! Any mismatch returns `Err(ShadowDiffMismatch)` immediately; callers in
//! `autoparser-shadow-diff` mode must abort rather than silently falling back.

use std::fmt;

use ace_source_ast::ast::{
    ConformRef, CtExpr, Expr, ExprKind, FnItem, Ident, Item, MatchPattern, Param, TypeAnn,
    TypeParamDecl,
};
use ace_source_ast::diag::{Diagnostic, Span};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShadowDiffMismatch {
    pub wave: &'static str,
    pub context: &'static str,
    pub field: &'static str,
    pub handwritten: String,
    pub autoparser: String,
}

impl fmt::Display for ShadowDiffMismatch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "shadow-diff mismatch [{}/{}] field `{}`: handwritten={}, autoparser={}",
            self.wave, self.context, self.field, self.handwritten, self.autoparser
        )
    }
}

impl std::error::Error for ShadowDiffMismatch {}

fn mismatch(
    context: &'static str,
    field: &'static str,
    handwritten: impl Into<String>,
    autoparser: impl Into<String>,
) -> ShadowDiffMismatch {
    ShadowDiffMismatch {
        wave: "wave0",
        context,
        field,
        handwritten: handwritten.into(),
        autoparser: autoparser.into(),
    }
}

fn w1_mismatch(
    context: &'static str,
    field: &'static str,
    handwritten: impl Into<String>,
    autoparser: impl Into<String>,
) -> ShadowDiffMismatch {
    ShadowDiffMismatch {
        wave: "wave1",
        context,
        field,
        handwritten: handwritten.into(),
        autoparser: autoparser.into(),
    }
}

fn w2_mismatch(
    context: &'static str,
    field: &'static str,
    handwritten: impl Into<String>,
    autoparser: impl Into<String>,
) -> ShadowDiffMismatch {
    ShadowDiffMismatch {
        wave: "wave2",
        context,
        field,
        handwritten: handwritten.into(),
        autoparser: autoparser.into(),
    }
}

fn w3_mismatch(
    context: &'static str,
    field: &'static str,
    handwritten: impl Into<String>,
    autoparser: impl Into<String>,
) -> ShadowDiffMismatch {
    ShadowDiffMismatch {
        wave: "wave3",
        context,
        field,
        handwritten: handwritten.into(),
        autoparser: autoparser.into(),
    }
}

fn w4_mismatch(
    context: &'static str,
    field: &'static str,
    handwritten: impl Into<String>,
    autoparser: impl Into<String>,
) -> ShadowDiffMismatch {
    ShadowDiffMismatch {
        wave: "wave4",
        context,
        field,
        handwritten: handwritten.into(),
        autoparser: autoparser.into(),
    }
}

pub fn compare_wave4_u32_vec(
    context: &'static str,
    hw: &[u32],
    ap: &[u32],
) -> Result<(), ShadowDiffMismatch> {
    if hw != ap {
        return Err(w4_mismatch(
            context,
            "node_ids",
            format!("{hw:?}"),
            format!("{ap:?}"),
        ));
    }
    Ok(())
}

pub fn compare_wave4_diag_opt(
    context: &'static str,
    hw: Option<&Diagnostic>,
    ap: Option<&Diagnostic>,
) -> Result<(), ShadowDiffMismatch> {
    match compare_first_diag_quadruple(context, hw, ap) {
        Ok(()) => Ok(()),
        Err(mut m) => {
            m.wave = "wave4";
            Err(m)
        }
    }
}

pub fn compare_wave4_kind_tag(
    context: &'static str,
    hw: &str,
    ap: &str,
) -> Result<(), ShadowDiffMismatch> {
    if hw != ap {
        return Err(w4_mismatch(context, "kind_tag", hw, ap));
    }
    Ok(())
}

/// Strict fail-closed 4-tuple comparator for Wave 3 first diagnostics
/// (`presence`, `stage`, `code`, `span.start`, `span.end`, `message`).
pub fn compare_first_diag_quadruple(
    context: &'static str,
    hw: Option<&Diagnostic>,
    ap: Option<&Diagnostic>,
) -> Result<(), ShadowDiffMismatch> {
    match (hw, ap) {
        (None, None) => Ok(()),
        (Some(h), Some(a)) => {
            if h.stage != a.stage {
                return Err(w3_mismatch(
                    context,
                    "diag.stage",
                    format!("{:?}", h.stage),
                    format!("{:?}", a.stage),
                ));
            }
            if h.code != a.code {
                return Err(w3_mismatch(context, "diag.code", &h.code, &a.code));
            }
            if h.span.start != a.span.start {
                return Err(w3_mismatch(
                    context,
                    "diag.span.start",
                    h.span.start.to_string(),
                    a.span.start.to_string(),
                ));
            }
            if h.span.end != a.span.end {
                return Err(w3_mismatch(
                    context,
                    "diag.span.end",
                    h.span.end.to_string(),
                    a.span.end.to_string(),
                ));
            }
            if h.message != a.message {
                return Err(w3_mismatch(
                    context,
                    "diag.message",
                    &h.message,
                    &a.message,
                ));
            }
            Ok(())
        }
        (Some(h), None) => Err(w3_mismatch(
            context,
            "diag.presence",
            format!("{:?}:{}@{}..{}:{}", h.stage, h.code, h.span.start, h.span.end, h.message),
            "None",
        )),
        (None, Some(a)) => Err(w3_mismatch(
            context,
            "diag.presence",
            "None",
            format!("{:?}:{}@{}..{}:{}", a.stage, a.code, a.span.start, a.span.end, a.message),
        )),
    }
}

pub fn compare_expr(
    context: &'static str,
    hw: &Expr,
    ap: &Expr,
) -> Result<(), ShadowDiffMismatch> {
    let hs = format!("{hw:?}");
    let as_ = format!("{ap:?}");
    if hs != as_ {
        return Err(w2_mismatch(context, "expr", hs, as_));
    }
    Ok(())
}

pub fn compare_match_pattern(
    context: &'static str,
    hw: &MatchPattern,
    ap: &MatchPattern,
) -> Result<(), ShadowDiffMismatch> {
    let hs = format!("{hw:?}");
    let as_ = format!("{ap:?}");
    if hs != as_ {
        return Err(w2_mismatch(context, "match_pattern", hs, as_));
    }
    Ok(())
}

pub fn compare_ct_expr(
    context: &'static str,
    hw: &CtExpr,
    ap: &CtExpr,
) -> Result<(), ShadowDiffMismatch> {
    if hw != ap {
        return Err(w2_mismatch(
            context,
            "ct_expr",
            format!("{hw:?}"),
            format!("{ap:?}"),
        ));
    }
    Ok(())
}

pub fn compare_ct_range(
    context: &'static str,
    hw: &(CtExpr, CtExpr),
    ap: &(CtExpr, CtExpr),
) -> Result<(), ShadowDiffMismatch> {
    if hw.0 != ap.0 {
        return Err(w2_mismatch(
            context,
            "ct_range.start",
            format!("{:?}", hw.0),
            format!("{:?}", ap.0),
        ));
    }
    if hw.1 != ap.1 {
        return Err(w2_mismatch(
            context,
            "ct_range.end",
            format!("{:?}", hw.1),
            format!("{:?}", ap.1),
        ));
    }
    Ok(())
}

pub fn compare_typed_lit_result(
    context: &'static str,
    hw: &Result<ExprKind, String>,
    ap: &Result<ExprKind, String>,
) -> Result<(), ShadowDiffMismatch> {
    let hs = format!("{hw:?}");
    let as_ = format!("{ap:?}");
    if hs != as_ {
        return Err(w2_mismatch(context, "typed_lit", hs, as_));
    }
    Ok(())
}

/// Strictly compare ordered `(pos, Diagnostic)` slices including `surface`.
pub fn compare_diag_slice(
    context: &'static str,
    hw: &[(u64, Diagnostic)],
    ap: &[(u64, Diagnostic)],
) -> Result<(), ShadowDiffMismatch> {
    if hw.len() != ap.len() {
        return Err(w1_mismatch(
            context,
            "diag.len",
            hw.len().to_string(),
            ap.len().to_string(),
        ));
    }
    for (i, ((hp, hd), (ap_pos, ad))) in hw.iter().zip(ap.iter()).enumerate() {
        if hp != ap_pos {
            return Err(w1_mismatch(
                context,
                "diag.pos",
                format!("#{i}:{hp}"),
                format!("#{i}:{ap_pos}"),
            ));
        }
        compare_diag_4tuple(context, hd, ad).map_err(|mut m| {
            m.wave = "wave1";
            m
        })?;
        if hd.surface != ad.surface {
            return Err(w1_mismatch(
                context,
                "diag.surface",
                format!("{:?}", hd.surface),
                format!("{:?}", ad.surface),
            ));
        }
    }
    Ok(())
}

pub fn compare_ident_exact(
    context: &'static str,
    hw: &Ident,
    ap: &Ident,
) -> Result<(), ShadowDiffMismatch> {
    if hw != ap {
        return Err(w1_mismatch(
            context,
            "ident",
            format!("{hw:?}"),
            format!("{ap:?}"),
        ));
    }
    Ok(())
}

pub fn compare_type_ann(
    context: &'static str,
    hw: &TypeAnn,
    ap: &TypeAnn,
) -> Result<(), ShadowDiffMismatch> {
    if hw != ap {
        return Err(w1_mismatch(
            context,
            "type_ann",
            format!("{hw:?}"),
            format!("{ap:?}"),
        ));
    }
    Ok(())
}

pub fn compare_type_param_decls(
    context: &'static str,
    hw: &[TypeParamDecl],
    ap: &[TypeParamDecl],
) -> Result<(), ShadowDiffMismatch> {
    if hw.len() != ap.len() {
        return Err(w1_mismatch(
            context,
            "type_params.len",
            hw.len().to_string(),
            ap.len().to_string(),
        ));
    }
    for (h, a) in hw.iter().zip(ap.iter()) {
        if h.name != a.name {
            return Err(w1_mismatch(
                context,
                "type_param.name",
                format!("{:?}", h.name),
                format!("{:?}", a.name),
            ));
        }
        if h.bound != a.bound {
            return Err(w1_mismatch(
                context,
                "type_param.bound",
                format!("{:?}", h.bound),
                format!("{:?}", a.bound),
            ));
        }
        if h.kind != a.kind {
            return Err(w1_mismatch(
                context,
                "type_param.kind",
                format!("{:?}", h.kind),
                format!("{:?}", a.kind),
            ));
        }
    }
    Ok(())
}

pub fn compare_conform_refs(
    context: &'static str,
    hw: &[ConformRef],
    ap: &[ConformRef],
) -> Result<(), ShadowDiffMismatch> {
    if hw.len() != ap.len() {
        return Err(w1_mismatch(
            context,
            "conform.len",
            hw.len().to_string(),
            ap.len().to_string(),
        ));
    }
    for (h, a) in hw.iter().zip(ap.iter()) {
        if h.name != a.name {
            return Err(w1_mismatch(
                context,
                "conform.name",
                format!("{:?}", h.name),
                format!("{:?}", a.name),
            ));
        }
        if h.args != a.args {
            return Err(w1_mismatch(
                context,
                "conform.args",
                format!("{:?}", h.args),
                format!("{:?}", a.args),
            ));
        }
        if h.assoc != a.assoc {
            return Err(w1_mismatch(
                context,
                "conform.assoc",
                format!("{:?}", h.assoc),
                format!("{:?}", a.assoc),
            ));
        }
    }
    Ok(())
}

pub fn compare_type_alias(
    context: &'static str,
    hw_name: &Ident,
    hw_target: &TypeAnn,
    ap_name: &Ident,
    ap_target: &TypeAnn,
) -> Result<(), ShadowDiffMismatch> {
    if hw_name != ap_name {
        return Err(w1_mismatch(
            context,
            "alias.name",
            format!("{hw_name:?}"),
            format!("{ap_name:?}"),
        ));
    }
    compare_type_ann(context, hw_target, ap_target)
}

pub fn compare_params(
    context: &'static str,
    hw: &[Param],
    ap: &[Param],
) -> Result<(), ShadowDiffMismatch> {
    if hw.len() != ap.len() {
        return Err(w1_mismatch(
            context,
            "params.len",
            hw.len().to_string(),
            ap.len().to_string(),
        ));
    }
    for (h, a) in hw.iter().zip(ap.iter()) {
        if h.name != a.name {
            return Err(w1_mismatch(
                context,
                "param.name",
                format!("{:?}", h.name),
                format!("{:?}", a.name),
            ));
        }
        if h.ty != a.ty {
            return Err(w1_mismatch(
                context,
                "param.ty",
                format!("{:?}", h.ty),
                format!("{:?}", a.ty),
            ));
        }
        if h.mode != a.mode {
            return Err(w1_mismatch(
                context,
                "param.mode",
                format!("{:?}", h.mode),
                format!("{:?}", a.mode),
            ));
        }
        let hd = format!("{:?}", h.default);
        let ad = format!("{:?}", a.default);
        if hd != ad {
            return Err(w1_mismatch(context, "param.default", hd, ad));
        }
        if h.span != a.span {
            return Err(w1_mismatch(
                context,
                "param.span",
                format!("{:?}", h.span),
                format!("{:?}", a.span),
            ));
        }
    }
    Ok(())
}

pub fn compare_fn_proto(
    context: &'static str,
    hw: &FnItem,
    ap: &FnItem,
) -> Result<(), ShadowDiffMismatch> {
    if hw.name != ap.name {
        return Err(w1_mismatch(
            context,
            "fn_proto.name",
            format!("{:?}", hw.name),
            format!("{:?}", ap.name),
        ));
    }
    compare_params(context, &hw.params, &ap.params)?;
    if hw.ret != ap.ret {
        return Err(w1_mismatch(
            context,
            "fn_proto.ret",
            format!("{:?}", hw.ret),
            format!("{:?}", ap.ret),
        ));
    }
    if hw.proto != ap.proto {
        return Err(w1_mismatch(
            context,
            "fn_proto.proto",
            hw.proto.to_string(),
            ap.proto.to_string(),
        ));
    }
    if hw.receiver != ap.receiver {
        return Err(w1_mismatch(
            context,
            "fn_proto.receiver",
            format!("{:?}", hw.receiver),
            format!("{:?}", ap.receiver),
        ));
    }
    if hw.owner != ap.owner {
        return Err(w1_mismatch(
            context,
            "fn_proto.owner",
            format!("{:?}", hw.owner),
            format!("{:?}", ap.owner),
        ));
    }
    if hw.span != ap.span {
        return Err(w1_mismatch(
            context,
            "fn_proto.span",
            format!("{:?}", hw.span),
            format!("{:?}", ap.span),
        ));
    }
    Ok(())
}

/// Strictly compare the diagnostic 4-tuple (`stage`, `code`, `span`, `message`).
pub fn compare_diag_4tuple(
    context: &'static str,
    hw: &Diagnostic,
    ap: &Diagnostic,
) -> Result<(), ShadowDiffMismatch> {
    if hw.stage != ap.stage {
        return Err(mismatch(
            context,
            "diag.stage",
            hw.stage.as_str(),
            ap.stage.as_str(),
        ));
    }
    if hw.code != ap.code {
        return Err(mismatch(context, "diag.code", &hw.code, &ap.code));
    }
    if hw.span != ap.span {
        return Err(mismatch(
            context,
            "diag.span",
            format!("{}..{}", hw.span.start, hw.span.end),
            format!("{}..{}", ap.span.start, ap.span.end),
        ));
    }
    if hw.message != ap.message {
        return Err(mismatch(context, "diag.message", &hw.message, &ap.message));
    }
    Ok(())
}

/// Strictly compare file-mode pragma extraction (`#[script]` / `#[rust]`).
pub fn compare_file_mode_pragma(
    hw: Option<(&str, Span)>,
    ap: Option<(&str, Span)>,
) -> Result<(), ShadowDiffMismatch> {
    match (hw, ap) {
        (None, None) => Ok(()),
        (Some((hw_name, hw_span)), Some((ap_name, ap_span))) => {
            if hw_name != ap_name {
                return Err(mismatch("file-mode", "pragma.name", hw_name, ap_name));
            }
            if hw_span != ap_span {
                return Err(mismatch(
                    "file-mode",
                    "pragma.span",
                    format!("{}..{}", hw_span.start, hw_span.end),
                    format!("{}..{}", ap_span.start, ap_span.end),
                ));
            }
            Ok(())
        }
        (Some((hw_name, hw_span)), None) => Err(mismatch(
            "file-mode",
            "pragma.presence",
            format!("{hw_name}@{}..{}", hw_span.start, hw_span.end),
            "None",
        )),
        (None, Some((ap_name, ap_span))) => Err(mismatch(
            "file-mode",
            "pragma.presence",
            "None",
            format!("{ap_name}@{}..{}", ap_span.start, ap_span.end),
        )),
    }
}

fn compare_ident(
    context: &'static str,
    field: &'static str,
    hw: &Ident,
    ap: &Ident,
) -> Result<(), ShadowDiffMismatch> {
    if hw.name != ap.name {
        return Err(mismatch(context, field, &hw.name, &ap.name));
    }
    if hw.span != ap.span {
        return Err(mismatch(
            context,
            field,
            format!("{}@{}..{}", hw.name, hw.span.start, hw.span.end),
            format!("{}@{}..{}", ap.name, ap.span.start, ap.span.end),
        ));
    }
    Ok(())
}

/// Strictly compare Wave 0 declaration projection outcome (`Item` or `(Span, Diagnostic)`).
pub fn compare_wave0_decl_outcome(
    context: &'static str,
    hw: &Result<Item, (Span, Diagnostic)>,
    ap: &Result<Item, (Span, Diagnostic)>,
) -> Result<(), ShadowDiffMismatch> {
    match (hw, ap) {
        (Ok(hw_item), Ok(ap_item)) => compare_wave0_item(context, hw_item, ap_item),
        (Err((hw_span, hw_diag)), Err((ap_span, ap_diag))) => {
            if hw_span != ap_span {
                return Err(mismatch(
                    context,
                    "err.span",
                    format!("{}..{}", hw_span.start, hw_span.end),
                    format!("{}..{}", ap_span.start, ap_span.end),
                ));
            }
            compare_diag_4tuple(context, hw_diag, ap_diag)
        }
        (Ok(hw_item), Err((_, ap_diag))) => Err(mismatch(
            context,
            "outcome.kind",
            format!("Ok({hw_item:?})"),
            format!("Err({ap_diag:?})"),
        )),
        (Err((_, hw_diag)), Ok(ap_item)) => Err(mismatch(
            context,
            "outcome.kind",
            format!("Err({hw_diag:?})"),
            format!("Ok({ap_item:?})"),
        )),
    }
}

fn compare_wave0_item(
    context: &'static str,
    hw: &Item,
    ap: &Item,
) -> Result<(), ShadowDiffMismatch> {
    match (hw, ap) {
        (Item::ExternType(h), Item::ExternType(a)) => {
            compare_ident(context, "extern_type.name", &h.name, &a.name)?;
            if h.span != a.span {
                return Err(mismatch(
                    context,
                    "extern_type.span",
                    format!("{}..{}", h.span.start, h.span.end),
                    format!("{}..{}", a.span.start, a.span.end),
                ));
            }
            Ok(())
        }
        (Item::UseRs(h), Item::UseRs(a)) => {
            if h.lang != a.lang {
                return Err(mismatch(context, "use_rs.lang", &h.lang, &a.lang));
            }
            compare_ident(context, "use_rs.provider", &h.provider, &a.provider)?;
            if h.span != a.span {
                return Err(mismatch(
                    context,
                    "use_rs.span",
                    format!("{}..{}", h.span.start, h.span.end),
                    format!("{}..{}", a.span.start, a.span.end),
                ));
            }
            Ok(())
        }
        (Item::UsePy(h), Item::UsePy(a)) => {
            if h.module.len() != a.module.len() {
                return Err(mismatch(
                    context,
                    "use_py.module.len",
                    h.module.len().to_string(),
                    a.module.len().to_string(),
                ));
            }
            for (hm, am) in h.module.iter().zip(a.module.iter()) {
                compare_ident(context, "use_py.module", hm, am)?;
            }
            if h.members.len() != a.members.len() {
                return Err(mismatch(
                    context,
                    "use_py.members.len",
                    h.members.len().to_string(),
                    a.members.len().to_string(),
                ));
            }
            for (hm, am) in h.members.iter().zip(a.members.iter()) {
                compare_ident(context, "use_py.members", hm, am)?;
            }
            if h.span != a.span {
                return Err(mismatch(
                    context,
                    "use_py.span",
                    format!("{}..{}", h.span.start, h.span.end),
                    format!("{}..{}", a.span.start, a.span.end),
                ));
            }
            Ok(())
        }
        _ => {
            let hs = format!("{hw:?}");
            let as_ = format!("{ap:?}");
            if hs != as_ {
                Err(mismatch(context, "item.variant", hs, as_))
            } else {
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ace_source_ast::ast::ExternTypeItem;
    use ace_source_ast::diag::Stage;

    #[test]
    fn diag_4tuple_detects_every_field_tamper() {
        let base = Diagnostic::new(
            Stage::Text,
            "source.legacy-tag-declaration",
            "the `tag` declaration was retired; use `enum`",
            Span { start: 10, end: 13 },
        );
        assert!(compare_diag_4tuple("tag", &base, &base).is_ok());

        let mut bad_stage = base.clone();
        bad_stage.stage = Stage::Bind;
        assert_eq!(
            compare_diag_4tuple("tag", &base, &bad_stage)
                .unwrap_err()
                .field,
            "diag.stage"
        );

        let mut bad_code = base.clone();
        bad_code.code = "source.other".to_string();
        assert_eq!(
            compare_diag_4tuple("tag", &base, &bad_code)
                .unwrap_err()
                .field,
            "diag.code"
        );

        let mut bad_span = base.clone();
        bad_span.span = Span { start: 11, end: 13 };
        assert_eq!(
            compare_diag_4tuple("tag", &base, &bad_span)
                .unwrap_err()
                .field,
            "diag.span"
        );

        let mut bad_msg = base.clone();
        bad_msg.message = "tampered".to_string();
        assert_eq!(
            compare_diag_4tuple("tag", &base, &bad_msg)
                .unwrap_err()
                .field,
            "diag.message"
        );
    }

    #[test]
    fn wave0_decl_outcome_detects_item_and_kind_tamper() {
        let item = Item::ExternType(ExternTypeItem {
            name: Ident {
                name: "Handle".to_string(),
                span: Span { start: 12, end: 18 },
            },
            span: Span { start: 0, end: 18 },
        });
        let ok_base: Result<Item, (Span, Diagnostic)> = Ok(item.clone());
        assert!(compare_wave0_decl_outcome("extern-type", &ok_base, &ok_base).is_ok());

        let mut mutated = item;
        if let Item::ExternType(ref mut et) = mutated {
            et.name.name = "Other".to_string();
        }
        assert_eq!(
            compare_wave0_decl_outcome("extern-type", &ok_base, &Ok(mutated))
                .unwrap_err()
                .field,
            "extern_type.name"
        );

        let err_out: Result<Item, (Span, Diagnostic)> = Err((
            Span { start: 0, end: 3 },
            Diagnostic::new(Stage::Text, "e", "m", Span { start: 0, end: 3 }),
        ));
        assert_eq!(
            compare_wave0_decl_outcome("extern-type", &ok_base, &err_out)
                .unwrap_err()
                .field,
            "outcome.kind"
        );
    }

    #[test]
    fn file_mode_pragma_detects_tamper() {
        let sp = Span { start: 2, end: 8 };
        assert!(compare_file_mode_pragma(Some(("script", sp)), Some(("script", sp))).is_ok());
        assert!(compare_file_mode_pragma(None, None).is_ok());
        assert_eq!(
            compare_file_mode_pragma(Some(("script", sp)), Some(("rust", sp)))
                .unwrap_err()
                .field,
            "pragma.name"
        );
        assert_eq!(
            compare_file_mode_pragma(Some(("script", sp)), Some(("script", Span { start: 3, end: 8 })))
                .unwrap_err()
                .field,
            "pragma.span"
        );
        assert_eq!(
            compare_file_mode_pragma(Some(("script", sp)), None)
                .unwrap_err()
                .field,
            "pragma.presence"
        );
    }

    #[test]
    fn wave1_comparators_detect_every_tamper() {
        use ace_source_ast::ast::{Block, ParamMode, Receiver, TypeParamKind, TypeRef, TypeWord};
        use ace_source_ast::diag::SurfaceFact;

        let sp = Span { start: 0, end: 3 };
        let d1 = Diagnostic::new(Stage::Text, "source.unsupported", "m", sp)
            .tagged(SurfaceFact::ProfileSurface);
        let d2 = Diagnostic::new(Stage::Text, "source.unsupported", "m", sp);
        assert!(compare_diag_slice("t", &[(0, d1.clone())], &[(0, d1.clone())]).is_ok());
        assert_eq!(
            compare_diag_slice("t", &[(0, d1.clone())], &[(1, d1.clone())])
                .unwrap_err()
                .field,
            "diag.pos"
        );
        assert_eq!(
            compare_diag_slice("t", &[(0, d1)], &[(0, d2)])
                .unwrap_err()
                .field,
            "diag.surface"
        );

        let ty_int = TypeAnn {
            kind: TypeRef::Builtin(TypeWord::Int),
            span: sp,
        };
        let ty_bool = TypeAnn {
            kind: TypeRef::Builtin(TypeWord::Bool),
            span: sp,
        };
        assert!(compare_type_ann("ty", &ty_int, &ty_int).is_ok());
        assert_eq!(
            compare_type_ann("ty", &ty_int, &ty_bool)
                .unwrap_err()
                .field,
            "type_ann"
        );

        let tp_a = TypeParamDecl {
            name: Ident { name: "T".into(), span: sp },
            bound: Some(Ident { name: "S".into(), span: sp }),
            kind: TypeParamKind::Type,
        };
        let mut tp_b = tp_a.clone();
        tp_b.bound = None;
        assert_eq!(
            compare_type_param_decls("tp", &[tp_a], &[tp_b])
                .unwrap_err()
                .field,
            "type_param.bound"
        );

        let cr_a = ConformRef {
            name: Ident { name: "Spec".into(), span: sp },
            args: vec![ty_int.clone()],
            assoc: vec![(Ident { name: "Item".into(), span: sp }, ty_int.clone())],
        };
        let mut cr_b = cr_a.clone();
        cr_b.assoc.clear();
        assert_eq!(
            compare_conform_refs("cr", &[cr_a], &[cr_b])
                .unwrap_err()
                .field,
            "conform.assoc"
        );

        let p_a = Param {
            span: sp,
            name: Ident { name: "x".into(), span: sp },
            ty: ty_int.clone(),
            mode: ParamMode::Default,
            default: None,
        };
        let mut p_b = p_a.clone();
        p_b.mode = ParamMode::Mut;
        assert_eq!(
            compare_params("p", &[p_a.clone()], &[p_b])
                .unwrap_err()
                .field,
            "param.mode"
        );

        let fn_a = FnItem {
            name: Ident { name: "f".into(), span: sp },
            type_params: vec![],
            params: vec![p_a],
            ret: ty_int,
            body: Block { stmts: vec![], span: sp },
            span: sp,
            receiver: Receiver::Free,
            owner: None,
            script: false,
            proto: true,
            test_attribute: None,
        };
        let mut fn_b = fn_a.clone();
        fn_b.ret = ty_bool;
        assert_eq!(
            compare_fn_proto("fp", &fn_a, &fn_b).unwrap_err().field,
            "fn_proto.ret"
        );
    }

    #[test]
    fn wave2_comparators_detect_every_tamper() {
        let sp = Span { start: 0, end: 4 };
        let e1 = Expr {
            kind: ExprKind::IntLit(42),
            span: sp,
        };
        let e2 = Expr {
            kind: ExprKind::IntLit(43),
            span: sp,
        };
        assert!(compare_expr("e", &e1, &e1).is_ok());
        assert_eq!(compare_expr("e", &e1, &e2).unwrap_err().field, "expr");

        let p1 = MatchPattern::IntLit(-5);
        let p2 = MatchPattern::Else;
        assert!(compare_match_pattern("p", &p1, &p1).is_ok());
        assert_eq!(
            compare_match_pattern("p", &p1, &p2).unwrap_err().field,
            "match_pattern"
        );

        let c1 = CtExpr::Int(1);
        let c2 = CtExpr::Int(2);
        assert!(compare_ct_expr("c", &c1, &c1).is_ok());
        assert_eq!(compare_ct_expr("c", &c1, &c2).unwrap_err().field, "ct_expr");
        assert_eq!(
            compare_ct_range("r", &(c1.clone(), c1.clone()), &(c1, c2))
                .unwrap_err()
                .field,
            "ct_range.end"
        );

        let t1: Result<ExprKind, String> = Ok(ExprKind::IntLit(1));
        let t2: Result<ExprKind, String> = Err("bad".to_string());
        assert!(compare_typed_lit_result("tl", &t1, &t1).is_ok());
        assert_eq!(
            compare_typed_lit_result("tl", &t1, &t2).unwrap_err().field,
            "typed_lit"
        );
    }

    #[test]
    fn wave3_first_diag_quadruple_detects_every_axis() {
        let base = Diagnostic::new(
            ace_source_ast::diag::Stage::Text,
            "source.syntax",
            "expected statement",
            Span { start: 3, end: 7 },
        );
        assert!(compare_first_diag_quadruple("w3", None, None).is_ok());
        assert!(compare_first_diag_quadruple("w3", Some(&base), Some(&base)).is_ok());
        assert_eq!(
            compare_first_diag_quadruple("w3", Some(&base), None)
                .unwrap_err()
                .field,
            "diag.presence"
        );
        assert_eq!(
            compare_first_diag_quadruple("w3", None, Some(&base))
                .unwrap_err()
                .field,
            "diag.presence"
        );
        let mut d_stage = base.clone();
        d_stage.stage = ace_source_ast::diag::Stage::Bind;
        assert_eq!(
            compare_first_diag_quadruple("w3", Some(&base), Some(&d_stage))
                .unwrap_err()
                .field,
            "diag.stage"
        );
        let mut d_code = base.clone();
        d_code.code = "source.unsupported".to_string();
        assert_eq!(
            compare_first_diag_quadruple("w3", Some(&base), Some(&d_code))
                .unwrap_err()
                .field,
            "diag.code"
        );
        let mut d_start = base.clone();
        d_start.span.start = 2;
        assert_eq!(
            compare_first_diag_quadruple("w3", Some(&base), Some(&d_start))
                .unwrap_err()
                .field,
            "diag.span.start"
        );
        let mut d_end = base.clone();
        d_end.span.end = 8;
        assert_eq!(
            compare_first_diag_quadruple("w3", Some(&base), Some(&d_end))
                .unwrap_err()
                .field,
            "diag.span.end"
        );
        let mut d_msg = base.clone();
        d_msg.message = "different".to_string();
        assert_eq!(
            compare_first_diag_quadruple("w3", Some(&base), Some(&d_msg))
                .unwrap_err()
                .field,
            "diag.message"
        );
    }

    #[test]
    fn wave4_comparators_detect_every_tamper() {
        assert!(compare_wave4_u32_vec("nodes", &[1, 2], &[1, 2]).is_ok());
        assert_eq!(
            compare_wave4_u32_vec("nodes", &[1, 2], &[1, 3])
                .unwrap_err()
                .field,
            "node_ids"
        );
        assert!(compare_wave4_kind_tag("tag", "Store(4)", "Store(4)").is_ok());
        assert_eq!(
            compare_wave4_kind_tag("tag", "Store(4)", "Other")
                .unwrap_err()
                .field,
            "kind_tag"
        );
        let d = Diagnostic::new(
            ace_source_ast::diag::Stage::Text,
            "source.config-document/structure",
            "empty",
            Span { start: 0, end: 0 },
        );
        assert!(compare_wave4_diag_opt("cfg", Some(&d), Some(&d)).is_ok());
        let err = compare_wave4_diag_opt("cfg", Some(&d), None).unwrap_err();
        assert_eq!(err.wave, "wave4");
        assert_eq!(err.field, "diag.presence");
    }
}
