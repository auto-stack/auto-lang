//! Declarative field transforms for ordinary Auto. Build concrete records
//! before name resolution without re-parsing text or running a host macro.
use super::ast::{Ident, Item, Program, TypeItem};
use super::cst::{SourceAnnotationKind, SourceMetadata};
use super::{stdlib_refs, SourceProfile, META_CAPABILITY};
use crate::atom_text::{Diagnostic, Span, Stage};
use ace_syntax_runtime::program::Matcher;
use std::collections::BTreeSet;

mod bodies;
mod components;
pub(in crate::source) mod entities;
mod entity_rules;
mod getters;
mod merge_bodies;
mod registry;
mod registry_emit;
mod selection;

pub(super) use components::merge;
pub(super) use entity_rules::parse_part;
mod setters;
#[cfg(test)]
mod tests;

pub(super) const MAX_TYPES: usize = 64;
pub(super) const MAX_ROUNDS: usize = 8;
pub(super) const MAX_FIELDS: usize = 2048;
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

/// A rule only declares an output name until the package binder has
/// resolved the explicit import. No field types are inferred from strings.
pub(super) struct ImportRule {
    pub source: RecordSource,
    pub methods: MethodRules,
}

pub(super) enum RecordSource {
    From { input: String, field: String },
    Entity { roots: Vec<String> },
    Registry(registry::Registry),
}

#[derive(Default)]
pub(super) struct MethodRules {
    pub getter: Option<(String, Span)>,
    pub setter: Option<(String, Span)>,
    pub body: Option<BodyRule>,
    pub merge: Option<MergeRule>,
}

pub(super) struct MergeRule {
    output: String,
    method: String,
    pub components: Vec<Component>,
    pub span: Span,
}

pub(super) struct Component {
    pub input: String,
    priority: f32,
    replace: bool,
    support: bool,
    deps: Vec<String>,
}

pub(super) struct BodyRule {
    output: String,
    inputs: Vec<String>,
    pub span: Span,
}

impl MethodRules {
    fn span(&self) -> Option<Span> {
        self.getter
            .as_ref()
            .or(self.setter.as_ref())
            .map(|a| a.1)
            .or_else(|| self.body.as_ref().map(|b| b.span))
            .or_else(|| self.merge.as_ref().map(|m| m.span))
    }

    // Each local round after the first sees only the composed method.
    fn advance(&mut self) {
        if let Some(rule) = &mut self.body {
            rule.inputs = vec![rule.output.clone()];
        }
    }
}

pub(super) struct Output {
    pub owner: String,
    pub name: String,
    pub span: Span,
    pub depth: usize,
    pub rule: Option<ImportRule>,
}

fn error(code: &str, message: &str, span: Span) -> Diagnostic {
    Diagnostic::new(Stage::Bind, code, message, span)
}

pub(super) fn budget(span: Span) -> Diagnostic {
    error(
        "source.cte.budget",
        "record generation exceeds 8 rounds, 64 records or 2048 fields",
        span,
    )
}

fn empty_record(name: String, span: Span, source: Span) -> TypeItem {
    TypeItem {
        name: Ident { name, span },
        type_params: vec![],
        instance: None,
        conforms: vec![],
        spec_memberships: vec![],
        fields: vec![],
        methods: vec![],
        span: source,
    }
}

/// The template context uses local spelling. The field types and receiver
/// keep their resolved identities even when imported under aliases.
pub(super) fn populate(
    source: &TypeItem,
    target: &mut TypeItem,
    input_name: &str,
    output_name: &str,
    field_template: &str,
    rules: &MethodRules,
) -> Result<(), Diagnostic> {
    let span = target.name.span;
    let mut seen = BTreeSet::new();
    if source.fields.is_empty() {
        render(field_template, input_name, Some(("x", 0)), span)?;
    }
    for (i, source) in source.fields.iter().enumerate() {
        let name = render(
            field_template,
            input_name,
            Some((&source.name.name, i)),
            span,
        )?;
        if !seen.insert(name.clone()) {
            return Err(error(
                "source.cte.duplicate",
                "duplicate generated field",
                span,
            ));
        }
        let mut field = source.clone();
        field.name.name = name;
        target.fields.push(field);
    }
    if let Some((template, span)) = &rules.getter {
        getters::generate(target, output_name, template, *span)?;
    }
    if let Some((template, span)) = &rules.setter {
        setters::generate(target, output_name, template, *span)?;
    }
    if let Some(rule) = &rules.body {
        bodies::generate(source, target, &rule.output, &rule.inputs, rule.span)?;
    }
    Ok(())
}

pub(super) fn expand(
    program: &mut Program,
    metadata: &SourceMetadata,
    capabilities: &[String],
) -> Result<(), Diagnostic> {
    declare(program, metadata, capabilities, false).map(|_| ())
}

pub(super) fn declare(
    program: &mut Program,
    metadata: &SourceMetadata,
    capabilities: &[String],
    package: bool,
) -> Result<Vec<Output>, Diagnostic> {
    use SourceAnnotationKind::{
        CtEntity, CtFields, CtFrom, CtGetters, CtMerge, CtMethods, CtRegistry, CtSetters,
    };
    let mut requests = Vec::new();
    let mut methods = std::collections::BTreeMap::<&String, MethodRules>::new();
    let mut owners = BTreeSet::new();
    for a in &metadata.annotations {
        match &a.kind {
            CtGetters { template } => {
                methods.entry(&a.declaration).or_default().getter =
                    Some((template.clone(), a.span));
            }
            CtSetters { template } => {
                methods.entry(&a.declaration).or_default().setter =
                    Some((template.clone(), a.span));
            }
            CtMethods { output, inputs } => {
                methods.entry(&a.declaration).or_default().body = Some(BodyRule {
                    output: output.clone(),
                    inputs: inputs.clone(),
                    span: a.span,
                });
            }
            CtMerge {
                output,
                method,
                components,
            } => {
                methods.entry(&a.declaration).or_default().merge =
                    Some(components::parse(output, method, components, a.span)?);
            }
            CtFields { .. } | CtFrom { .. } | CtEntity { .. } | CtRegistry { .. } => {
                if !owners.insert(&a.declaration) {
                    return Err(error(
                        "source.cte.duplicate",
                        "only one generation rule per record",
                        a.span,
                    ));
                }
                requests.push(a);
            }
            _ => {}
        }
    }
    for (decl, rules) in &methods {
        if !owners.contains(*decl) {
            return Err(error(
                "source.cte.record",
                "method generation requires ct_fields, ct_from or ct_entity",
                rules.span().expect("nonempty method request"),
            ));
        }
    }
    let Some(first) = requests.first() else {
        return Ok(Vec::new());
    };
    if !capabilities.iter().any(|c| c == META_CAPABILITY) {
        return Err(error(
            "source.cte.meta-capability",
            "record generation requires cte.meta.fields/v1",
            first.span,
        ));
    }
    let mut taken = stdlib_refs::declared_names(program);
    taken.extend(metadata.projected_type_names.iter().cloned());
    let mut generated: Vec<TypeItem> = Vec::new();
    let mut outputs = Vec::new();
    let mut fields_left = MAX_FIELDS;
    for attr in requests {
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
                error(
                    "source.cte.record",
                    "expected a concrete source record",
                    span,
                )
            })?;
        let mut rules = methods.remove(&attr.declaration).unwrap_or_default();
        if matches!(&attr.kind, CtRegistry { .. }) {
            if rules.span().is_some() {
                return Err(error(
                    "source.cte.record",
                    "ct_registry generates its own lookup and lifecycle methods",
                    span,
                ));
            }
            if !capabilities.iter().any(|c| c == super::METHOD_CAPABILITY) {
                return Err(error(
                    "source.cte.method-capability",
                    "ct_registry requires cte.meta.methods/v1",
                    span,
                ));
            }
        }
        if matches!(&attr.kind, CtEntity { .. }) {
            if rules.body.is_some() || rules.merge.is_some() {
                return Err(error(
                    "source.cte.record",
                    "ct_entity discovers methods and cannot select explicit bodies",
                    span,
                ));
            }
            if !capabilities.iter().any(|c| c == super::METHOD_CAPABILITY) {
                return Err(error(
                    "source.cte.method-capability",
                    "ct_entity requires cte.meta.methods/v1",
                    span,
                ));
            }
        }
        if let Some(merge) = &rules.merge {
            if !matches!(&attr.kind, CtFrom { .. }) || rules.body.is_some() {
                return Err(error(
                    "source.cte.record",
                    "ct_merge requires ct_from and cannot be combined with ct_methods",
                    merge.span,
                ));
            }
        }
        if let Some(site) = rules
            .body
            .as_ref()
            .map(|b| b.span)
            .or_else(|| rules.merge.as_ref().map(|m| m.span))
        {
            if !capabilities.iter().any(|c| c == super::METHOD_CAPABILITY) {
                return Err(error(
                    "source.cte.method-capability",
                    if rules.merge.is_some() {
                        "ct_merge requires cte.meta.methods/v1"
                    } else {
                        "ct_methods requires cte.meta.methods/v1"
                    },
                    site,
                ));
            }
        }
        let mut reserve = |name: String,
                           depth: usize,
                           rule: Option<ImportRule>|
         -> Result<TypeItem, Diagnostic> {
            if outputs.len() >= MAX_TYPES || depth > MAX_ROUNDS {
                return Err(budget(span));
            }
            if !taken.insert(name.clone()) {
                return Err(error(
                    "source.cte.duplicate",
                    "duplicate generated record",
                    span,
                ));
            }
            outputs.push(Output {
                owner: attr.declaration.clone(),
                name: name.clone(),
                span,
                depth,
                rule,
            });
            Ok(empty_record(name, span, seed.span))
        };
        match &attr.kind {
            CtFields { templates } => {
                let start = generated.len();
                for (i, pair) in templates.chunks_exact(2).enumerate() {
                    let input = if i == 0 {
                        seed
                    } else {
                        &generated[start + i - 1]
                    };
                    fields_left = fields_left
                        .checked_sub(input.fields.len())
                        .ok_or_else(|| budget(span))?;
                    let ty = input.name.name.as_str();
                    let name = render(&pair[0], ty, None, span)?;
                    let mut next = reserve(name.clone(), i + 1, None)?;
                    populate(input, &mut next, ty, &name, &pair[1], &rules)?;
                    rules.advance();
                    generated.push(next);
                }
            }
            CtFrom { .. } | CtEntity { .. } | CtRegistry { .. } => {
                if !package
                    || !seed.fields.is_empty()
                    || !seed.methods.is_empty()
                    || !seed.conforms.is_empty()
                    || !seed.spec_memberships.is_empty()
                {
                    return Err(error(
                        "source.cte.record",
                        "ct_from, ct_entity and ct_registry require an empty package rule record",
                        span,
                    ));
                }
                let (name, source) = match &attr.kind {
                    CtFrom {
                        input,
                        record,
                        field,
                    } => {
                        components::identifier(input, span)?;
                        let source = RecordSource::From {
                            input: input.clone(),
                            field: field.clone(),
                        };
                        (render(record, input, None, span)?, source)
                    }
                    CtRegistry {
                        record,
                        ledger,
                        entries,
                    } => {
                        let name = components::identifier(record, span)?;
                        let source =
                            RecordSource::Registry(registry::parse(ledger, entries, span)?);
                        (name, source)
                    }
                    CtEntity { record, roots } => {
                        if !(1..=8).contains(&roots.len()) {
                            return Err(budget(span));
                        }
                        for root in roots {
                            components::identifier(root, span)?;
                        }
                        let source = RecordSource::Entity {
                            roots: roots.clone(),
                        };
                        (render(record, &roots[0], None, span)?, source)
                    }
                    _ => unreachable!(),
                };
                let rule = ImportRule {
                    source,
                    methods: rules,
                };
                generated.push(reserve(name, 0, Some(rule))?);
            }
            _ => unreachable!(),
        }
    }
    program.items.extend(generated.into_iter().map(Item::Type));
    Ok(outputs)
}
