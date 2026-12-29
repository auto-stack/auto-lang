//! Resolve one component group using bound types and their original names.
use super::{error, MergeRule};
use crate::atom_text::{Diagnostic, Span};
use crate::source::ast::{FnItem, ParamMode, Receiver, TypeAnn, TypeItem, TypeRef, TypeWord};
use std::collections::BTreeMap;

#[cfg(test)]
mod tests;

fn component_error(span: Span) -> Diagnostic {
    error(
        "source.cte.component",
        "ct_merge requires a bounded component list with known dependencies and a participating method",
        span,
    )
}

fn invalid(span: Span) -> Diagnostic {
    error(
        "source.cte.method",
        "ct_merge requires one compatible instance implementation per participating type",
        span,
    )
}

fn ambiguous(span: Span) -> Diagnostic {
    error(
        "source.cte.ambiguous",
        "ct_merge cannot resolve tied implementations; specify a distinct priority",
        span,
    )
}

/// Each bit represents one of the at most eight explicitly named components.
/// The transitive closure deduplicates repeated edges and diamond paths.
/// Support vertices participate in both counting and cycle detection.
fn dependencies(rule: &MergeRule) -> Result<Vec<u8>, Diagnostic> {
    let n = rule.components.len();
    if !(1..=8).contains(&n) {
        return Err(component_error(rule.span));
    }
    let names: BTreeMap<_, _> = rule
        .components
        .iter()
        .enumerate()
        .map(|(i, c)| (c.input.as_str(), i))
        .collect();
    if names.len() != n {
        return Err(component_error(rule.span));
    }
    let mut edges = vec![0u8; n];
    for (i, c) in rule.components.iter().enumerate() {
        for dep in &c.deps {
            let Some(&j) = names.get(dep.as_str()) else {
                return Err(component_error(rule.span));
            };
            edges[i] |= 1 << j;
        }
    }
    for k in 0..n {
        let via = edges[k];
        for row in &mut edges {
            if *row & (1 << k) != 0 {
                *row |= via;
            }
        }
    }
    if edges
        .iter()
        .enumerate()
        .any(|(i, row)| *row & (1 << i) != 0)
    {
        return Err(error(
            "source.cte.cycle",
            "circular ct_merge component dependencies",
            rule.span,
        ));
    }
    Ok(edges)
}

fn integer(ty: &TypeAnn) -> bool {
    matches!(ty.kind, TypeRef::Builtin(TypeWord::Int | TypeWord::I32))
}

fn signature(
    owner: &TypeItem,
    method: &FnItem,
    span: Span,
) -> Result<(Receiver, usize), Diagnostic> {
    if method.owner.as_ref().map(|id| &id.name) != Some(&owner.name.name)
        || !method.type_params.is_empty()
        || method.proto
        || method.script
        || method.test_attribute.is_some()
    {
        return Err(invalid(span));
    }
    match method.params.as_slice() {
        [] => {}
        [p] if p.mode == ParamMode::Default
            && p.default.is_none()
            && integer(&p.ty)
            && p.name.name != "self" => {}
        _ => return Err(invalid(span)),
    }
    match method.receiver {
        Receiver::View if integer(&method.ret) && !method.body.stmts.is_empty() => {}
        Receiver::Mut
            if matches!(
                method.ret.kind,
                TypeRef::Builtin(TypeWord::Void) | TypeRef::Inferred
            ) => {}
        _ => return Err(invalid(span)),
    }
    Ok((method.receiver, method.params.len()))
}

pub(super) fn select<'a>(
    rule: &MergeRule,
    components: &[(&str, &'a TypeItem)],
) -> Result<Vec<(&'a TypeItem, &'a FnItem)>, Diagnostic> {
    if components.len() != rule.components.len() {
        return Err(component_error(rule.span));
    }
    let deps = dependencies(rule)?;
    let mut group = None;
    let mut candidates = Vec::new();
    let mut replace = false;
    for (i, c) in rule.components.iter().enumerate() {
        if !c.priority.is_finite() {
            return Err(component_error(rule.span));
        }
        if c.support {
            continue;
        }
        let owner = components[i].1;
        let mut matches = owner.methods.iter().filter(|m| m.name.name == rule.method);
        let method = matches.next().ok_or_else(|| invalid(rule.span))?;
        let sig = signature(owner, method, rule.span)?;
        if matches.next().is_some() || *group.get_or_insert(sig) != sig {
            return Err(invalid(rule.span));
        }
        replace |= c.replace;
        candidates.push((i, method));
    }

    let Some((receiver, _)) = group else {
        return Err(component_error(rule.span));
    };
    // A replacement triggers selection. It does not outrank higher priority.
    // No name or declaration-order tiebreak is allowed for equal maxima.
    if replace || receiver == Receiver::View {
        let rank = |i: usize, j: usize| {
            let (a, b) = (&rule.components[i], &rule.components[j]);
            a.priority
                .total_cmp(&b.priority)
                .then_with(|| a.replace.cmp(&b.replace))
                .then_with(|| deps[i].count_ones().cmp(&deps[j].count_ones()))
        };
        candidates.sort_by(|a, b| rank(b.0, a.0));
        if candidates.len() > 1 && rank(candidates[0].0, candidates[1].0).is_eq() {
            return Err(ambiguous(rule.span));
        }
        candidates.truncate(1);
    } else {
        let order = |i: usize, j: usize| {
            rule.components[i]
                .priority
                .total_cmp(&rule.components[j].priority)
                .then_with(|| components[i].0.cmp(components[j].0))
        };
        candidates.sort_by(|a, b| order(a.0, b.0));
        if candidates
            .windows(2)
            .any(|pair| order(pair[0].0, pair[1].0).is_eq())
        {
            return Err(ambiguous(rule.span));
        }
    }
    Ok(candidates
        .into_iter()
        .map(|(i, method)| (components[i].1, method))
        .collect())
}
