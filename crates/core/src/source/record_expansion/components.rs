//! Bind one explicitly declared component group to one projected record.
//! Identity resolution happens in the ordinary package binder.
use super::{error, merge_bodies, render, selection, Component, MergeRule};
use crate::atom_text::{Diagnostic, Span};
use crate::source::ast::TypeItem;
use std::collections::BTreeSet;

pub(super) fn identifier(text: &str, span: Span) -> Result<String, Diagnostic> {
    if text.contains('{') {
        return Err(error(
            "source.cte.name",
            "expected literal identifiers for component and record rules",
            span,
        ));
    }
    render(text, "", None, span)
}

pub(super) fn parse(
    output: &str,
    method: &str,
    specs: &[[String; 4]],
    span: Span,
) -> Result<MergeRule, Diagnostic> {
    let output = identifier(output, span)?;
    let method = identifier(method, span)?;
    let budget = || {
        error(
            "source.cte.budget",
            "ct_merge exceeds the component or metadata limit",
            span,
        )
    };
    if !(1..=8).contains(&specs.len()) {
        return Err(budget());
    }
    let mut components = Vec::with_capacity(specs.len());
    let mut seen = BTreeSet::new();
    for [name, weight, mode, dependencies] in specs {
        let input = identifier(name, span)?;
        if !seen.insert(name) {
            return Err(error(
                "source.cte.duplicate",
                "duplicate ct_merge component",
                span,
            ));
        }
        if weight.len() > 64 || dependencies.len() > 8 * (super::MAX_NAME + 1) {
            return Err(budget());
        }
        let priority = weight
            .parse::<f32>()
            .ok()
            .filter(|f| f.is_finite())
            .ok_or_else(|| {
                error(
                    "source.cte.component",
                    "expected a finite component priority",
                    span,
                )
            })?;
        let (replace, support) = match mode.as_str() {
            "normal" => (false, false),
            "replace" => (true, false),
            "support" => (false, true),
            _ => {
                return Err(error(
                    "source.cte.component",
                    "expected normal, replace or support",
                    span,
                ))
            }
        };
        let mut deps = Vec::new();
        for dep in dependencies.split_ascii_whitespace() {
            if deps.len() >= 8 {
                return Err(budget());
            }
            deps.push(identifier(dep, span)?);
        }
        components.push(Component {
            input,
            priority,
            replace,
            support,
            deps,
        });
    }
    Ok(MergeRule {
        output,
        method,
        components,
        span,
    })
}

pub(in crate::source) fn merge(
    layout: &TypeItem,
    target: &mut TypeItem,
    rule: &MergeRule,
    components: &[(&str, &TypeItem)],
) -> Result<(), Diagnostic> {
    if target.fields.iter().any(|f| f.name.name == rule.output)
        || target.methods.iter().any(|m| m.name.name == rule.output)
    {
        return Err(error(
            "source.cte.duplicate",
            "ct_merge would shadow a generated member",
            rule.span,
        ));
    }
    let selected = selection::select(rule, components)?;
    merge_bodies::generate(layout, target, &rule.output, &selected, rule.span)
}
