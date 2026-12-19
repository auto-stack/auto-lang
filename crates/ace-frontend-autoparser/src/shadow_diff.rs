//! Fail-closed shadow-diff comparator between handwritten `project.rs` and
//! AOT-generated `ace-frontend-autoparser` (PLAN-017).
//!
//! Any mismatch returns `Err(ShadowDiffMismatch)` immediately; callers in
//! `autoparser-shadow-diff` mode must abort rather than silently falling back.

use std::fmt;

use ace_source_ast::ast::{Ident, Item};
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
}
