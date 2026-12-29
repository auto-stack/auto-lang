//! Discover the component graph from resolved record types. A link names a
//! dependency; only an owned scalar field contributes storage to the entity.
use super::*;
use crate::source::ast::{TypeRef, TypeWord};
use std::collections::BTreeMap;

const MAX_COMPONENTS: usize = 8;
const MAX_METHODS: usize = 32;

#[derive(Clone, Debug)]
pub(in crate::source) struct Part {
    pub base: bool,
    pub borrowed: BTreeSet<String>,
    /// Original method name -> (priority, replace).
    pub policies: BTreeMap<String, (f32, bool)>,
}

struct Node<'a> {
    original: &'a str,
    ty: &'a TypeItem,
    deps: Vec<String>,
}

fn invalid(message: &str, span: Span) -> Diagnostic {
    error("source.cte.component", message, span)
}

fn limit(span: Span) -> Diagnostic {
    error(
        "source.cte.budget",
        "ct_entity exceeds eight reachable components or 32 method groups",
        span,
    )
}

// Both the active path and the completed graph count against the same
// budget. Even a malformed chain can recurse at most eight edges.
fn visit<'a>(
    id: &str,
    registry: &BTreeMap<String, Part>,
    lookup: &impl Fn(&str) -> Option<(&'a str, &'a TypeItem)>,
    active: &mut BTreeSet<String>,
    found: &mut BTreeMap<String, Node<'a>>,
    span: Span,
) -> Result<(), Diagnostic> {
    if found.contains_key(id) {
        return Ok(());
    }
    if !active.insert(id.to_owned()) {
        return Err(error(
            "source.cte.cycle",
            "circular entity component link",
            span,
        ));
    }
    if active.len() + found.len() > MAX_COMPONENTS {
        return Err(limit(span));
    }
    let (Some(part), Some((original, ty))) = (registry.get(id), lookup(id)) else {
        return Err(invalid(
            "expected a public component in the entity package",
            span,
        ));
    };
    let mut links = BTreeSet::new();
    for field in &ty.fields {
        if let TypeRef::Record(link) = &field.ty.kind {
            links.insert(link.name.as_str());
            if links.len() > MAX_COMPONENTS {
                return Err(limit(span));
            }
        }
    }
    if !part.base {
        for (key, implicit) in registry {
            if implicit.base {
                links.insert(key.as_str());
                if links.len() > MAX_COMPONENTS {
                    return Err(limit(span));
                }
            }
        }
    }
    for dep in &links {
        visit(dep, registry, lookup, active, found, span)?;
    }
    active.remove(id);
    found.insert(
        id.to_owned(),
        Node {
            original,
            ty,
            deps: links.into_iter().map(str::to_owned).collect(),
        },
    );
    Ok(())
}

fn collect_fields(
    layout: &mut TypeItem,
    nodes: &BTreeMap<String, Node<'_>>,
    registry: &BTreeMap<String, Part>,
    span: Span,
) -> Result<(), Diagnostic> {
    // Compare the normalized scalar kinds, but keep each owner's original
    // type and read-only flag. A borrower cannot weaken the owner's access.
    let mut owners = BTreeMap::new();
    let mut uses = Vec::new();
    for (id, node) in nodes {
        let part = &registry[id];
        let mut names = BTreeSet::new();
        let mut matched = 0;
        for field in &node.ty.fields {
            let name = field.name.name.as_str();
            if !names.insert(name) {
                return Err(error(
                    "source.cte.duplicate",
                    "duplicate component field",
                    span,
                ));
            }
            let kind = match field.ty.kind {
                TypeRef::Record(_) => continue,
                TypeRef::Builtin(TypeWord::Int | TypeWord::I32) => TypeWord::Int,
                TypeRef::Builtin(TypeWord::Bool) => TypeWord::Bool,
                _ => {
                    return Err(invalid(
                        "expected an integer, boolean or component link",
                        span,
                    ))
                }
            };
            if part.borrowed.contains(name) {
                matched += 1;
                uses.push((name, kind));
                continue;
            }
            if owners.insert(name, kind).is_some() {
                return Err(error(
                    "source.cte.duplicate",
                    "multiple owners of an entity field",
                    span,
                ));
            }
            if owners.len() > MAX_FIELDS {
                return Err(budget(span));
            }
            let mut slot = field.clone();
            slot.span = span;
            slot.name.span = span;
            slot.ty.span = span;
            layout.fields.push(slot);
        }
        if matched != part.borrowed.len() {
            return Err(invalid(
                "borrowed name must denote a scalar field of this component",
                span,
            ));
        }
    }
    for (name, kind) in uses {
        if owners.get(name) != Some(&kind) {
            return Err(error(
                "source.cte.ownership",
                "borrowed entity field has no owner of the same type",
                span,
            ));
        }
    }
    Ok(())
}

pub(in crate::source) fn generate<'a>(
    target: &mut TypeItem,
    roots: &[String],
    registry: &BTreeMap<String, Part>,
    lookup: impl Fn(&str) -> Option<(&'a str, &'a TypeItem)>,
    rules: &MethodRules,
    output_name: &str,
    span: Span,
) -> Result<(), Diagnostic> {
    if roots.is_empty() {
        return Err(invalid("ct_entity requires at least one root", span));
    }
    if roots.len() > MAX_COMPONENTS {
        return Err(limit(span));
    }
    let mut nodes = BTreeMap::new();
    let mut active = BTreeSet::new();
    for (i, root) in roots.iter().enumerate() {
        if roots[..i].contains(root) {
            return Err(error("source.cte.duplicate", "duplicate entity root", span));
        }
        visit(root, registry, &lookup, &mut active, &mut nodes, span)?;
    }

    // The map is ordered by bound identity. Root order, aliases and traversal
    // order cannot affect field indices or the association of policies.
    let mut layout = empty_record(target.name.name.clone(), span, span);
    collect_fields(&mut layout, &nodes, registry, span)?;
    let mut groups = BTreeSet::new();
    for (id, node) in &nodes {
        let mut declared = BTreeSet::new();
        for method in &node.ty.methods {
            let name = method.name.name.as_str();
            if !declared.insert(name) {
                return Err(error(
                    "source.cte.duplicate",
                    "duplicate component method",
                    span,
                ));
            }
            groups.insert(name);
            if groups.len() > MAX_METHODS {
                return Err(limit(span));
            }
        }
        for name in registry[id].policies.keys() {
            if !declared.contains(name.as_str()) {
                return Err(invalid("component policy names an unknown method", span));
            }
        }
    }

    // Build off to the side: a later method may still fail to resolve.
    let mut entity = target.clone();
    populate(
        &layout,
        &mut entity,
        output_name,
        output_name,
        "{field}",
        rules,
    )
    .map_err(|mut diagnostic| {
        diagnostic.span = span;
        diagnostic
    })?;
    let sources: Vec<_> = nodes.values().map(|n| (n.original, n.ty)).collect();
    for method in groups {
        // Support nodes must remain in the graph even when they contribute
        // no implementation. Their identities affect specificity.
        let components = nodes
            .iter()
            .map(|(id, node)| {
                let (priority, replace) = registry[id]
                    .policies
                    .get(method)
                    .copied()
                    .unwrap_or((0.0, false));
                Component {
                    input: id.clone(),
                    priority,
                    replace,
                    support: !node.ty.methods.iter().any(|m| m.name.name == method),
                    deps: node.deps.clone(),
                }
            })
            .collect();
        let rule = MergeRule {
            output: method.to_owned(),
            method: method.to_owned(),
            components,
            span,
        };
        components::merge(&layout, &mut entity, &rule, &sources)?;
    }
    *target = entity;
    Ok(())
}
