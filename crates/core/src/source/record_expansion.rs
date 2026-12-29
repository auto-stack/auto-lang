//! Declarative field transforms for standalone Auto. Build concrete records
//! before name resolution without re-parsing text or running a host macro.
use super::ast::{Ident, Item, Program, TypeItem};
use super::cst::{SourceAnnotationKind, SourceMetadata};
use super::{stdlib_refs, SourceProfile, META_CAPABILITY};
use crate::atom_text::{Diagnostic, Span, Stage};
use ace_syntax_runtime::program::Matcher;
use std::collections::BTreeSet;

#[cfg(test)]
mod tests;

const MAX_TYPES: usize = 64;
const MAX_FIELDS: usize = 2048;
const MAX_TEMPLATE: usize = 256;
const MAX_NAME: usize = 128;

fn render(
    template: &str,
    ty: &str,
    field: Option<(&str, usize)>,
    span: Span,
) -> Result<String, Diagnostic> {
    let bad_name = || {
        Diagnostic::new(
            Stage::Bind,
            "source.cte.name",
            "invalid ct_fields template or generated identifier",
            span,
        )
    };
    let too_long = || {
        Diagnostic::new(
            Stage::Bind,
            "source.cte.budget",
            "ct_fields exceeds 256 template bytes or 128 identifier bytes",
            span,
        )
    };
    if template.len() > MAX_TEMPLATE {
        return Err(too_long());
    }
    let mut name = String::new();
    let mut rest = template;
    while !rest.is_empty() {
        let index;
        let part = if let Some(tail) = rest.strip_prefix("{type}") {
            rest = tail;
            ty
        } else if let Some(tail) = rest.strip_prefix("{field}") {
            rest = tail;
            field.ok_or_else(bad_name)?.0
        } else if let Some(tail) = rest.strip_prefix("{index}") {
            rest = tail;
            index = field.ok_or_else(bad_name)?.1.to_string();
            &index
        } else {
            let n = rest.find('{').unwrap_or(rest.len());
            if n == 0 {
                return Err(bad_name());
            }
            let (literal, tail) = rest.split_at(n);
            rest = tail;
            literal
        };
        if part.len() > MAX_NAME - name.len() {
            return Err(too_long());
        }
        name.push_str(part);
    }
    if name.is_empty()
        || name == "_"
        || name.as_bytes()[0].is_ascii_digit()
        || !name.bytes().all(|b| b == b'_' || b.is_ascii_alphanumeric())
        || super::cst::profile_grammar(SourceProfile::Auto)
            .map_err(|_| bad_name())?
            .program()
            .scanner
            .rules
            .iter()
            .any(|r| matches!(&r.matcher, Matcher::Literal(word) if word == &name))
    {
        return Err(bad_name());
    }
    Ok(name)
}

pub(super) fn expand(
    program: &mut Program,
    metadata: &SourceMetadata,
    capabilities: &[String],
) -> Result<(), Diagnostic> {
    let mut requests = metadata
        .annotations
        .iter()
        .filter_map(|a| match &a.kind {
            SourceAnnotationKind::CtFields { templates } => Some((a, templates)),
            _ => None,
        })
        .peekable();
    let Some((first, _)) = requests.peek() else {
        return Ok(());
    };
    if !capabilities.iter().any(|c| c == META_CAPABILITY) {
        return Err(Diagnostic::new(
            Stage::Bind,
            "source.cte.meta-capability",
            "ct_fields requires cte.meta.fields/v1",
            first.span,
        ));
    }
    let mut taken = stdlib_refs::declared_names(program);
    taken.extend(metadata.projected_type_names.iter().cloned());
    let mut generated: Vec<TypeItem> = Vec::new();
    let mut fields_left = MAX_FIELDS;
    for (attr, templates) in requests {
        let span = attr.span;
        let seed = program
            .items
            .iter()
            .find_map(|item| match item {
                Item::Type(t)
                    if t.name.name == attr.declaration
                        && t.type_params.is_empty()
                        && t.instance.is_none() =>
                {
                    Some(t)
                }
                _ => None,
            })
            .ok_or_else(|| {
                Diagnostic::new(
                    Stage::Bind,
                    "source.cte.record",
                    "ct_fields requires a concrete source record",
                    span,
                )
            })?;
        let budget = || {
            Diagnostic::new(
                Stage::Bind,
                "source.cte.budget",
                "ct_fields permits 64 generated records and 2048 generated fields per source",
                span,
            )
        };
        let duplicate = |name: &str| {
            Diagnostic::new(
                Stage::Bind,
                "source.cte.duplicate",
                format!("ct_fields would duplicate the name `{name}`"),
                span,
            )
        };
        let mut previous: Option<usize> = None;
        for pair in templates.chunks_exact(2) {
            let input = match previous {
                Some(i) => &generated[i],
                None => seed,
            };
            if generated.len() >= MAX_TYPES {
                return Err(budget());
            }
            fields_left = fields_left
                .checked_sub(input.fields.len())
                .ok_or_else(budget)?;
            let ty = input.name.name.as_str();
            let name = render(&pair[0], ty, None, span)?;
            if !taken.insert(name.clone()) {
                return Err(duplicate(&name));
            }
            let mut seen = BTreeSet::new();
            let mut fields = Vec::with_capacity(input.fields.len());
            if input.fields.is_empty() {
                render(&pair[1], ty, Some(("x", 0)), span)?;
            }
            for (i, source) in input.fields.iter().enumerate() {
                let field_name = render(&pair[1], ty, Some((&source.name.name, i)), span)?;
                if !seen.insert(field_name.clone()) {
                    return Err(duplicate(&field_name));
                }
                let mut field = source.clone();
                field.name.name = field_name;
                fields.push(field);
            }
            previous = Some(generated.len());
            generated.push(TypeItem {
                name: Ident { name, span },
                type_params: vec![],
                instance: None,
                conforms: vec![],
                spec_memberships: vec![],
                fields,
                methods: vec![],
                span: seed.span,
            });
        }
    }
    // A failure in any round leaves the caller's AST unchanged.
    program.items.extend(generated.into_iter().map(Item::Type));
    Ok(())
}
