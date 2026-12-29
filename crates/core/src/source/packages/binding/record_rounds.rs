//! Cross-module record transforms. Reserve names before imports are checked.
//! Populate imported records after the binder has assigned nominal identities.
use super::*;

#[cfg(test)]
mod component_tests;
#[cfg(test)]
mod tests;
use crate::source::record_expansion::{self as records, ImportRule};

struct Pending {
    name: String,
    request: ImportRule,
    span: Span,
    input: String,
    // Symbols in rule order, independent of the spelling of import aliases.
    components: Vec<String>,
}

impl Pending {
    fn dependencies(&self) -> impl Iterator<Item = (&str, Span)> {
        let layout = (self.input.as_str(), self.span);
        std::iter::once(layout).chain(self.request.methods.merge.iter().flat_map(move |rule| {
            self.components
                .iter()
                .map(move |id| (id.as_str(), rule.span))
        }))
    }
}

#[derive(Default)]
pub(super) struct Rounds {
    // Symbol -> longest generation path, including every local ct_fields round.
    depth: BTreeMap<String, usize>,
    pending: BTreeMap<String, Pending>,
    fields: usize,
}

impl Rounds {
    pub(super) fn declare(
        &mut self,
        key: &str,
        unit: &mut PackageSyntax,
        caps: &[String],
    ) -> Result<(), PackageDiagnostic> {
        let (pkg, module) = split_key(key);
        let start = unit.program.items.len();
        let outputs = records::declare(&mut unit.program, &unit.source_metadata, caps, true)
            .map_err(|diagnostic| PackageDiagnostic {
                module: key.into(),
                function: None,
                diagnostic,
            })?;
        for (output, item) in outputs.into_iter().zip(&unit.program.items[start..]) {
            let Item::Type(ty) = item else { unreachable!() };
            self.fields += ty.fields.len();
            if self.depth.len() + self.pending.len() >= records::MAX_TYPES
                || self.fields > records::MAX_FIELDS
            {
                return Err(PackageDiagnostic {
                    module: key.into(),
                    function: None,
                    diagnostic: records::budget(output.span),
                });
            }
            if unit
                .declarations
                .insert(output.name.clone(), output.span)
                .is_some()
                || unit.spec_exports.contains(&output.name)
                || unit.specs.iter().any(|s| s.name.name == output.name)
            {
                return Err(fail(
                    key,
                    "source.cte.duplicate",
                    "generated record shadows a declaration",
                    output.span,
                ));
            }
            if unit.type_exports.contains(&output.owner) {
                unit.exports.insert(output.name.clone());
                unit.type_exports.insert(output.name.clone());
            }
            let owner = type_symbol(pkg, module, &output.name);
            if let Some(request) = output.rule {
                self.pending.insert(
                    owner,
                    Pending {
                        name: output.name,
                        request,
                        span: output.span,
                        input: String::new(),
                        components: Vec::new(),
                    },
                );
            } else {
                self.depth.insert(owner, output.depth);
            }
        }
        Ok(())
    }

    pub(super) fn bind(
        &mut self,
        owner: &str,
        walker: &Walker<'_>,
        offset: usize,
    ) -> Result<(), PackageDiagnostic> {
        let Some(pending) = self.pending.get_mut(owner) else {
            return Ok(());
        };
        let request = &mut pending.request;
        // Use the explicit import binding directly. A second lookup by
        // spelling could reinterpret e.g. an alias called Iter as a builtin.
        let imported = |name: &str| {
            walker.binds.get(name).filter(|b| {
                b.is_type
                    && walker.units[walker.key]
                        .imports
                        .iter()
                        .any(|i| i.bound_name() == name)
            })
        };
        let Some(binding) = imported(&request.input) else {
            return Err(fail(
                walker.key,
                "source.cte.record",
                "ct_from expects an explicitly imported record",
                pending.span,
            ));
        };
        pending.input = binding.symbol.clone();
        sh(&mut pending.span, offset);
        let rules = &mut request.methods;
        for (_, span) in [&mut rules.getter, &mut rules.setter].into_iter().flatten() {
            sh(span, offset);
        }
        if let Some(body) = &mut rules.body {
            sh(&mut body.span, offset);
        }
        if let Some(rule) = &mut rules.merge {
            // The layout may itself be a component, but no component can
            // contribute twice under different aliases.
            for component in &rule.components {
                let Some(binding) = imported(&component.input) else {
                    return Err(fail(
                        walker.key,
                        "source.cte.component",
                        "ct_merge expects explicitly imported components",
                        rule.span,
                    ));
                };
                if pending.components.contains(&binding.symbol) {
                    return Err(fail(
                        walker.key,
                        "source.cte.duplicate",
                        "duplicate ct_merge component type",
                        rule.span,
                    ));
                }
                pending.components.push(binding.symbol.clone());
            }
            sh(&mut rule.span, offset);
        }
        Ok(())
    }

    pub(super) fn finish(
        mut self,
        items: &mut [Item],
        segments: &[PackageSegment],
        type_origins: &BTreeMap<String, (String, String, String)>,
        origins: &mut BTreeMap<String, (String, String, String)>,
        walks: &mut BTreeSet<String>,
    ) -> Result<(), PackageDiagnostic> {
        if self.pending.is_empty() {
            return Ok(());
        }
        let indices: BTreeMap<_, _> = items
            .iter()
            .enumerate()
            .filter_map(|(i, item)| match item {
                Item::Type(t) => Some((t.name.name.clone(), i)),
                _ => None,
            })
            .collect();
        while !self.pending.is_empty() {
            // Freeze the ready set at the round boundary. Declaration and
            // directory order have no effect on which fields can be read.
            let ready: Vec<_> = self
                .pending
                .iter()
                .filter(|(_, job)| {
                    job.dependencies()
                        .all(|(id, _)| !self.pending.contains_key(id))
                })
                .map(|(k, _)| k.clone())
                .collect();
            if ready.is_empty() {
                // With no ready jobs every remaining record has a pending
                // dependency. Follow those edges to report a real cycle,
                // rather than an unrelated downstream record waiting on it.
                let mut current = self.pending.keys().next().unwrap().as_str();
                let mut seen = BTreeSet::new();
                let span = loop {
                    let (next, span) = self.pending[current]
                        .dependencies()
                        .find(|(id, _)| self.pending.contains_key(*id))
                        .expect("blocked record has a pending dependency");
                    if !seen.insert(current) {
                        break span;
                    }
                    current = next;
                };
                return Err(locate_flat(
                    segments,
                    Diagnostic::new(
                        Stage::Bind,
                        "source.cte.cycle",
                        "circular record generation dependencies",
                        span,
                    ),
                ));
            }
            for owner in ready {
                let job = self.pending.remove(&owner).unwrap();
                let reject = || {
                    locate_flat(
                        segments,
                        Diagnostic::new(
                            Stage::Bind,
                            "source.cte.record",
                            "ct_from requires a concrete imported record",
                            job.span,
                        ),
                    )
                };
                let index = *indices.get(&owner).ok_or_else(reject)?;
                let Item::Type(mut target) = items[index].clone() else {
                    return Err(reject());
                };
                let concrete = |id: &str| match &items[*indices.get(id)?] {
                    Item::Type(t) if t.type_params.is_empty() && t.instance.is_none() => Some(t),
                    _ => None,
                };
                let input = concrete(&job.input).ok_or_else(reject)?;
                let mut depth = 1;
                for (id, span) in job.dependencies() {
                    depth = depth.max(self.depth.get(id).copied().unwrap_or(0) + 1);
                    if depth > records::MAX_ROUNDS {
                        return Err(locate_flat(segments, records::budget(span)));
                    }
                }
                self.fields += input.fields.len();
                if self.fields > records::MAX_FIELDS {
                    return Err(locate_flat(segments, records::budget(job.span)));
                }
                records::populate(
                    input,
                    &mut target,
                    &job.request.input,
                    &job.name,
                    &job.request.field,
                    &job.request.methods,
                )
                .map_err(|d| locate_flat(segments, d))?;
                if let Some(rule) = &job.request.methods.merge {
                    let mut components = Vec::with_capacity(job.components.len());
                    for id in &job.components {
                        let (Some((_, _, name)), Some(ty)) = (type_origins.get(id), concrete(id))
                        else {
                            return Err(locate_flat(
                                segments,
                                Diagnostic::new(
                                    Stage::Bind,
                                    "source.cte.component",
                                    "ct_merge requires concrete imported components",
                                    rule.span,
                                ),
                            ));
                        };
                        components.push((name.as_str(), ty));
                    }
                    records::merge(input, &mut target, rule, &components)
                        .map_err(|d| locate_flat(segments, d))?;
                }
                let (pkg, module, name) = type_origins.get(&owner).ok_or_else(reject)?;
                for method in &target.methods {
                    let sym = format!("{owner}.{}", method.name.name);
                    walks.insert(sym.clone());
                    origins.insert(
                        sym,
                        (
                            pkg.clone(),
                            module.clone(),
                            format!("{name}.{}", method.name.name),
                        ),
                    );
                }
                items[index] = Item::Type(target);
                self.depth.insert(owner, depth);
            }
        }
        Ok(())
    }
}
