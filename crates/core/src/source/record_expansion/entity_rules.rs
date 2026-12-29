//! Declaration-local component options. Edges come from the resolved
//! record field types, never from spelling or an entity-side edge list.
use super::{
    components::identifier, entities::Part, error, Diagnostic, Span, MAX_FIELDS, MAX_NAME,
};
use std::collections::{BTreeMap, BTreeSet};

pub(in crate::source) fn parse_part(
    mode: &str,
    borrowed: &str,
    policies: &[[String; 3]],
    span: Span,
) -> Result<Part, Diagnostic> {
    let invalid = || {
        error(
            "source.cte.component",
            "expected normal or base, named imports and finite normal or replace method priorities",
            span,
        )
    };
    let duplicate = || {
        error(
            "source.cte.duplicate",
            "duplicate borrowed field or component method policy",
            span,
        )
    };
    let base = match mode {
        "base" => true,
        "normal" => false,
        _ => return Err(invalid()),
    };
    if borrowed.len() > MAX_FIELDS * (MAX_NAME + 1) || policies.len() > 32 {
        return Err(super::budget(span));
    }
    let mut fields = BTreeSet::new();
    for name in borrowed.split_ascii_whitespace() {
        if fields.len() == MAX_FIELDS {
            return Err(super::budget(span));
        }
        if !fields.insert(identifier(name, span)?) {
            return Err(duplicate());
        }
    }
    let mut methods = BTreeMap::new();
    for [method, priority, mode] in policies {
        let name = identifier(method, span)?;
        if priority.len() > 64 {
            return Err(super::budget(span));
        }
        let priority = priority
            .parse::<f32>()
            .ok()
            .filter(|n| n.is_finite())
            .ok_or_else(invalid)?;
        let replace = match mode.as_str() {
            "normal" => false,
            "replace" => true,
            _ => return Err(invalid()),
        };
        if methods.insert(name, (priority, replace)).is_some() {
            return Err(duplicate());
        }
    }
    Ok(Part {
        base,
        borrowed: fields,
        policies: methods,
    })
}
