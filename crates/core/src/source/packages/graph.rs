//! Phase 3 (`SP3-B`, `PLAN-1313`): Native non-flattened lazy package graph
//! addressed by `(ModuleId, LocalSpan)` with zero flat-source concatenation or
//! offset shifting, and demand-driven `use`-subgraph global initialization.

use super::{unit_key, PackageDiagnostic, PackageModuleInput};
use crate::atom_text::{Diagnostic, Stage};
use crate::source::item_tree::{
    instantiate_style_template, scan_module_item_tree, ContentHash, ExportKind, LocalSpan,
    ModuleItemTree, NegativeDep, StyleDefKind, TopItemSkeleton, UseSkeleton,
};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// Canonical module identifier (`"<package>::<module>"`), independent of flat offsets.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ModuleId(pub String);

impl ModuleId {
    pub fn new(package: &str, module: &str) -> Self {
        Self(unit_key(package, module))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn package(&self) -> &str {
        self.0.split_once("::").map(|(p, _)| p).unwrap_or(&self.0)
    }

    pub fn module_name(&self) -> &str {
        self.0.split_once("::").map(|(_, m)| m).unwrap_or(&self.0)
    }
}

/// Native source location inside one module's original UTF-8 bytes (never shifted).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ModuleSpan {
    pub module: ModuleId,
    pub span: LocalSpan,
}

/// Diagnostic carrying a native `(ModuleId, LocalSpan)` without flat offset projection.
#[derive(Clone, Debug)]
pub struct ModuleDiagnostic {
    pub location: ModuleSpan,
    pub diagnostic: Diagnostic,
}

impl ModuleDiagnostic {
    pub fn new(
        module: ModuleId,
        code: &'static str,
        message: impl Into<String>,
        span: LocalSpan,
    ) -> Self {
        Self {
            location: ModuleSpan { module, span },
            diagnostic: Diagnostic::new(Stage::Bind, code, message, span.into()),
        }
    }

    pub fn into_package_diagnostic(self) -> PackageDiagnostic {
        let mut diag = self.diagnostic;
        diag.span = self.location.span.into();
        PackageDiagnostic {
            module: self.location.module.0,
            function: None,
            diagnostic: diag,
        }
    }
}

/// Exported declaration metadata resolved lazily from a module's Tier A skeleton.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct PackageExport {
    pub module: ModuleId,
    pub name: String,
    pub kind: ExportKind,
    pub is_pub: bool,
    pub span: LocalSpan,
    pub sig_hash: ContentHash,
}

/// Result of demand-driven `use`-subgraph initialization planning from `entry`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SubgraphInitPlan {
    pub module_init_order: Vec<ModuleId>,
    pub global_init_order: Vec<(ModuleId, String)>,
    pub visited_modules: BTreeSet<ModuleId>,
}

/// Order-independent lazy package graph addressed natively by [`ModuleId`] and [`LocalSpan`].
#[derive(Debug, Default)]
pub struct LazyPackageGraph {
    sources: BTreeMap<ModuleId, String>,
    trees: BTreeMap<ModuleId, ModuleItemTree>,
    exports: BTreeMap<ModuleId, BTreeMap<String, PackageExport>>,
    negative_deps: BTreeSet<NegativeDep>,
}

impl LazyPackageGraph {
    /// Construct a graph from raw inputs with ZERO scanning or parsing upfront.
    pub fn new(inputs: Vec<PackageModuleInput>) -> Self {
        let mut sources = BTreeMap::new();
        for input in inputs {
            let id = ModuleId::new(&input.package, &input.module_id_clean());
            sources.insert(id, input.source);
        }
        Self {
            sources,
            trees: BTreeMap::new(),
            exports: BTreeMap::new(),
            negative_deps: BTreeSet::new(),
        }
    }

    /// Construct from `(package, module, source)` tuples cleanly.
    pub fn from_modules<I>(modules: I) -> Self
    where
        I: IntoIterator<Item = (String, String, String)>,
    {
        let mut sources = BTreeMap::new();
        for (pkg, module, source) in modules {
            sources.insert(ModuleId::new(&pkg, &module), source);
        }
        Self {
            sources,
            trees: BTreeMap::new(),
            exports: BTreeMap::new(),
            negative_deps: BTreeSet::new(),
        }
    }

    pub fn module_ids(&self) -> Vec<ModuleId> {
        self.sources.keys().cloned().collect()
    }

    pub fn scanned_modules(&self) -> Vec<ModuleId> {
        self.trees.keys().cloned().collect()
    }

    pub fn negative_deps(&self) -> &BTreeSet<NegativeDep> {
        &self.negative_deps
    }

    pub fn source_of(&self, module: &ModuleId) -> Option<&str> {
        self.sources.get(module).map(String::as_str)
    }

    /// Lazily scan `module` on demand (`scan_module_item_tree`), caching the Tier A tree.
    pub fn ensure_scanned(&mut self, module: &ModuleId) -> Result<&ModuleItemTree, ModuleDiagnostic> {
        if !self.trees.contains_key(module) {
            let src = self.sources.get(module).ok_or_else(|| {
                ModuleDiagnostic::new(
                    module.clone(),
                    "source.module-not-found",
                    format!("module `{}` is not registered", module.as_str()),
                    LocalSpan { start: 0, end: 0 },
                )
            })?;
            let tree = scan_module_item_tree(module.as_str(), src).map_err(|d| ModuleDiagnostic {
                location: ModuleSpan {
                    module: module.clone(),
                    span: LocalSpan {
                        start: d.span.start,
                        end: d.span.end,
                    },
                },
                diagnostic: d,
            })?;
            self.trees.insert(module.clone(), tree);
        }
        Ok(&self.trees[module])
    }

    /// Resolve a `use` target `(target_module, optional_imported_item)` using native module IDs.
    pub fn resolve_use_target(
        &self,
        from: &ModuleId,
        use_decl: &UseSkeleton,
    ) -> Option<(ModuleId, Option<String>)> {
        let pkg = from.package();
        let mod_name = from.module_name();
        let path = &use_decl.module_path;
        if path.is_empty() {
            return None;
        }

        // Case 1: whole module path (`use a: sym` or whole-module import `use a`).
        if let Some(target) = self.match_registered_module(pkg, mod_name, path) {
            return Some((target, None));
        }

        // Case 2: `use mod.item` or `use pkg.mod.item` (when symbols list is empty and len >= 2).
        if use_decl.symbols.is_empty() && path.len() >= 2 {
            let mod_prefix = &path[..path.len() - 1];
            let item = path[path.len() - 1].clone();
            if let Some(target) = self.match_registered_module(pkg, mod_name, mod_prefix) {
                return Some((target, Some(item)));
            }
        }
        None
    }

    fn match_registered_module(
        &self,
        from_pkg: &str,
        from_mod: &str,
        segments: &[String],
    ) -> Option<ModuleId> {
        if segments.is_empty() {
            return None;
        }
        if segments[0] == "super" {
            if let Some(cands) = super::binding::resolve_super_candidates(from_mod, segments) {
                for cand in cands {
                    let id = ModuleId::new(from_pkg, &cand.join("."));
                    if self.sources.contains_key(&id) {
                        return Some(id);
                    }
                }
            }
            return None;
        }
        let same_pkg = ModuleId::new(from_pkg, &segments.join("."));
        if self.sources.contains_key(&same_pkg) {
            return Some(same_pkg);
        }
        if segments.len() >= 2 {
            let cross_pkg = ModuleId::new(&segments[0], &segments[1..].join("."));
            if self.sources.contains_key(&cross_pkg) {
                return Some(cross_pkg);
            }
        }
        None
    }

    /// Collect and cache public exports (including `pub use` re-exports) of `module` lazily.
    pub fn exports_of(
        &mut self,
        module: &ModuleId,
    ) -> Result<BTreeMap<String, PackageExport>, ModuleDiagnostic> {
        let mut stack = Vec::new();
        self.exports_of_with_stack(module, &mut stack)
    }

    fn exports_of_with_stack(
        &mut self,
        module: &ModuleId,
        visiting: &mut Vec<ModuleId>,
    ) -> Result<BTreeMap<String, PackageExport>, ModuleDiagnostic> {
        if let Some(cached) = self.exports.get(module) {
            return Ok(cached.clone());
        }
        if visiting.contains(module) {
            let tree = self.ensure_scanned(module)?;
            let span = tree
                .uses
                .iter()
                .find(|u| u.is_pub)
                .map(|u| u.span)
                .unwrap_or(LocalSpan { start: 0, end: 0 });
            return Err(ModuleDiagnostic::new(
                module.clone(),
                "source.use-cycle",
                format!("cyclic `pub use` re-export involving `{}`", module.as_str()),
                span,
            ));
        }

        visiting.push(module.clone());
        let tree = self.ensure_scanned(module)?.clone();
        let mut map = BTreeMap::new();
        for item in &tree.items {
            if let Some((name, kind, is_pub, span, sig_hash)) = export_item_meta(item) {
                if is_pub {
                    map.insert(
                        name.clone(),
                        PackageExport {
                            module: module.clone(),
                            name,
                            kind,
                            is_pub,
                            span,
                            sig_hash,
                        },
                    );
                }
            }
        }

        for u in &tree.uses {
            if !u.is_pub {
                continue;
            }
            let Some((target, item_opt)) = self.resolve_use_target(module, u) else {
                self.negative_deps.insert(NegativeDep::MissingModule {
                    from_module: module.as_str().to_string(),
                    target_module: u.module_path.join("."),
                });
                continue;
            };
            let target_exports = match self.exports_of_with_stack(&target, visiting) {
                Ok(e) => e,
                Err(err) => {
                    visiting.pop();
                    return Err(err);
                }
            };
            if let Some(item_name) = item_opt {
                if let Some(exp) = target_exports.get(&item_name) {
                    let bound = u.alias.as_ref().unwrap_or(&item_name).clone();
                    map.insert(bound, exp.clone());
                } else {
                    self.negative_deps.insert(NegativeDep::MissingSymbol {
                        from_module: module.as_str().to_string(),
                        name: item_name,
                    });
                }
            } else if u.symbols.is_empty() {
                if let Some(alias) = &u.alias {
                    let _ = alias;
                } else {
                    for (k, v) in target_exports {
                        map.insert(k, v);
                    }
                }
            } else {
                for sym in &u.symbols {
                    if let Some(exp) = target_exports.get(sym) {
                        let bound = if u.symbols.len() == 1 {
                            u.alias.as_ref().unwrap_or(sym).clone()
                        } else {
                            sym.clone()
                        };
                        map.insert(bound, exp.clone());
                    } else {
                        self.negative_deps.insert(NegativeDep::MissingSymbol {
                            from_module: module.as_str().to_string(),
                            name: sym.clone(),
                        });
                    }
                }
            }
        }
        visiting.pop();
        self.exports.insert(module.clone(), map.clone());
        Ok(map)
    }

    /// Resolve an identifier visible in `from` lazily, checking local declarations first
    /// and scanning ONLY the `use` targets that could provide `name`.
    pub fn resolve_symbol(
        &mut self,
        from: &ModuleId,
        name: &str,
    ) -> Result<Option<PackageExport>, ModuleDiagnostic> {
        let tree = self.ensure_scanned(from)?.clone();
        for item in &tree.items {
            if let Some((iname, kind, is_pub, span, sig_hash)) = export_item_meta(item) {
                if iname == name {
                    return Ok(Some(PackageExport {
                        module: from.clone(),
                        name: iname,
                        kind,
                        is_pub,
                        span,
                        sig_hash,
                    }));
                }
            }
        }
        for u in &tree.uses {
            let Some((target, item_opt)) = self.resolve_use_target(from, u) else {
                self.negative_deps.insert(NegativeDep::MissingModule {
                    from_module: from.as_str().to_string(),
                    target_module: u.module_path.join("."),
                });
                continue;
            };
            let lookup_name = if let Some(item) = &item_opt {
                let bound = u.alias.as_deref().unwrap_or(item.as_str());
                if bound == name {
                    item.as_str()
                } else {
                    continue;
                }
            } else if u.symbols.is_empty() {
                if let Some(alias) = &u.alias {
                    if alias == name {
                        name
                    } else {
                        continue;
                    }
                } else {
                    name
                }
            } else if let Some(found) = u.symbols.iter().find(|s| {
                if u.symbols.len() == 1 {
                    u.alias.as_deref().unwrap_or(s.as_str()) == name
                } else {
                    s.as_str() == name
                }
            }) {
                found.as_str()
            } else {
                continue;
            };
            let target_exports = self.exports_of(&target)?;
            if let Some(exp) = target_exports.get(lookup_name) {
                return Ok(Some(exp.clone()));
            }
        }
        self.negative_deps.insert(NegativeDep::MissingSymbol {
            from_module: from.as_str().to_string(),
            name: name.to_string(),
        });
        Ok(None)
    }

    /// Compute the topological global + module initialization plan strictly for the
    /// `use`-reachable subgraph of `entry`, skipping modules in `already_initialized`
    /// and never scanning unrelated modules in the package.
    pub fn init_plan_for(
        &mut self,
        entry: &ModuleId,
        already_initialized: &BTreeSet<ModuleId>,
    ) -> Result<SubgraphInitPlan, ModuleDiagnostic> {
        let mut visited = BTreeSet::new();
        let mut queue = VecDeque::new();
        if !already_initialized.contains(entry) {
            queue.push_back(entry.clone());
        }
        while let Some(cur) = queue.pop_front() {
            if !visited.insert(cur.clone()) {
                continue;
            }
            let tree = self.ensure_scanned(&cur)?.clone();
            // Validate pub-use cycles eagerly only on reachable modules.
            let _ = self.exports_of(&cur)?;
            for u in &tree.uses {
                if let Some((target, _)) = self.resolve_use_target(&cur, u) {
                    if !already_initialized.contains(&target) && !visited.contains(&target) {
                        queue.push_back(target);
                    }
                }
            }
        }

        // Index reachable globals and helper function bodies by `(ModuleId, name)`.
        let mut globals: BTreeMap<(ModuleId, String), LocalSpan> = BTreeMap::new();
        let mut global_init_refs: BTreeMap<(ModuleId, String), BTreeSet<String>> = BTreeMap::new();
        let mut fn_refs: BTreeMap<(ModuleId, String), BTreeSet<String>> = BTreeMap::new();
        let mut import_map: BTreeMap<ModuleId, BTreeMap<String, (ModuleId, String)>> =
            BTreeMap::new();
        let mut module_aliases: BTreeMap<ModuleId, BTreeMap<String, ModuleId>> = BTreeMap::new();

        for m_id in &visited {
            let tree = self.trees[m_id].clone();
            let src = self.sources[m_id].as_str();
            let mut local_imports = BTreeMap::new();
            let mut local_aliases = BTreeMap::new();
            for u in &tree.uses {
                if let Some((target, item_opt)) = self.resolve_use_target(m_id, u) {
                    if let Some(item) = item_opt {
                        let bound = u.alias.as_ref().unwrap_or(&item).clone();
                        local_imports.insert(bound, (target, item));
                    } else if u.symbols.is_empty() {
                        let alias = u
                            .alias
                            .clone()
                            .unwrap_or_else(|| {
                                target
                                    .module_name()
                                    .rsplit('.')
                                    .next()
                                    .unwrap_or(target.module_name())
                                    .to_string()
                            });
                        local_aliases.insert(alias, target.clone());
                        if let Some(target_tree) = self.trees.get(&target) {
                            for item in &target_tree.items {
                                if let Some((iname, _, true, _, _)) = export_item_meta(item) {
                                    local_imports
                                        .entry(iname.clone())
                                        .or_insert_with(|| (target.clone(), iname));
                                }
                            }
                        }
                    } else {
                        for sym in &u.symbols {
                            let bound = if u.symbols.len() == 1 {
                                u.alias.as_ref().unwrap_or(sym).clone()
                            } else {
                                sym.clone()
                            };
                            local_imports.insert(bound, (target.clone(), sym.clone()));
                        }
                    }
                }
            }
            import_map.insert(m_id.clone(), local_imports);
            module_aliases.insert(m_id.clone(), local_aliases);

            for item in &tree.items {
                match item {
                    TopItemSkeleton::Global(g) => {
                        let full = g.span.slice(src);
                        let rhs = split_top_level_initializer(full).unwrap_or("");
                        let refs = extract_lexical_refs(rhs);
                        globals.insert((m_id.clone(), g.name.clone()), g.span);
                        global_init_refs.insert((m_id.clone(), g.name.clone()), refs);
                    }
                    TopItemSkeleton::Fn(f) => {
                        if let Some(body) = f.body {
                            let refs = extract_lexical_refs(body.span.slice(src));
                            fn_refs.insert((m_id.clone(), f.name.clone()), refs);
                        }
                    }
                    _ => {}
                }
            }
        }

        // Compute transitive global read closure (direct + reachable function calls).
        let mut deps: BTreeMap<(ModuleId, String), BTreeSet<(ModuleId, String)>> = BTreeMap::new();
        for g_key in globals.keys() {
            let mut dep_globals = BTreeSet::new();
            let mut seen_nodes: BTreeSet<(ModuleId, String, bool)> = BTreeSet::new();
            let mut work = vec![(g_key.0.clone(), g_key.1.clone(), true)];
            while let Some((cur_mod, cur_name, is_global)) = work.pop() {
                if !seen_nodes.insert((cur_mod.clone(), cur_name.clone(), is_global)) {
                    continue;
                }
                let raw_refs = if is_global {
                    global_init_refs.get(&(cur_mod.clone(), cur_name.clone()))
                } else {
                    fn_refs.get(&(cur_mod.clone(), cur_name.clone()))
                };
                let Some(refs) = raw_refs else {
                    continue;
                };
                for r in refs {
                    if let Some((alias, member)) = r.split_once('.') {
                        if let Some(target_mod) =
                            module_aliases.get(&cur_mod).and_then(|m| m.get(alias))
                        {
                            let target_key = (target_mod.clone(), member.to_string());
                            if globals.contains_key(&target_key) {
                                dep_globals.insert(target_key.clone());
                                work.push((target_key.0, target_key.1, true));
                            } else if fn_refs.contains_key(&target_key) {
                                work.push((target_key.0, target_key.1, false));
                            }
                        }
                        continue;
                    }
                    let same_key = (cur_mod.clone(), r.clone());
                    if globals.contains_key(&same_key) {
                        dep_globals.insert(same_key.clone());
                        work.push((same_key.0, same_key.1, true));
                        continue;
                    }
                    if fn_refs.contains_key(&same_key) {
                        work.push((same_key.0, same_key.1, false));
                        continue;
                    }
                    if let Some((target_mod, orig_name)) = import_map
                        .get(&cur_mod)
                        .and_then(|m| m.get(r))
                    {
                        let target_key = (target_mod.clone(), orig_name.clone());
                        if globals.contains_key(&target_key) {
                            dep_globals.insert(target_key.clone());
                            work.push((target_key.0, target_key.1, true));
                        } else if fn_refs.contains_key(&target_key) {
                            work.push((target_key.0, target_key.1, false));
                        }
                    }
                }
            }
            dep_globals.remove(g_key);
            deps.insert(g_key.clone(), dep_globals);
        }

        // Deterministic Kahn topological sort matching `binding.rs` (`BTreeMap` keys = G-ORD).
        let mut global_init_order: Vec<(ModuleId, String)> = Vec::new();
        let mut pending = deps.clone();
        while !pending.is_empty() {
            let ready: Vec<(ModuleId, String)> = pending
                .iter()
                .filter(|(_, d)| d.is_empty())
                .map(|(k, _)| k.clone())
                .collect();
            if ready.is_empty() {
                let first = pending.keys().next().expect("non-empty cycle").clone();
                let names: Vec<String> = pending
                    .keys()
                    .map(|(m, g)| format!("{}.{}", m.as_str(), g))
                    .collect();
                let span = globals[&first];
                return Err(ModuleDiagnostic::new(
                    first.0,
                    "source.module-init-cycle",
                    format!("value initialization cycle: {}", names.join(" -> ")),
                    span,
                ));
            }
            for g in &ready {
                global_init_order.push(g.clone());
                pending.remove(g);
            }
            for d in pending.values_mut() {
                for g in &ready {
                    d.remove(g);
                }
            }
        }

        // Group into module initialization order (max-rank rule matching `binding.rs`).
        let mut module_init_order: Vec<ModuleId> = Vec::new();
        let mut rank: BTreeMap<ModuleId, usize> = BTreeMap::new();
        for (pos, (m, _)) in global_init_order.iter().enumerate() {
            rank.insert(m.clone(), pos);
            if !module_init_order.contains(m) {
                module_init_order.push(m.clone());
            }
        }
        module_init_order.sort_by_key(|m| rank[m]);
        // Append reachable global-free dependency modules in deterministic order (optional).
        // Verify intra-module interleaving consistency matching `binding.rs`.
        let mut done: BTreeSet<(ModuleId, String)> = BTreeSet::new();
        for m_id in &module_init_order {
            let mine: Vec<(ModuleId, String)> = global_init_order
                .iter()
                .filter(|(gm, _)| gm == m_id)
                .cloned()
                .collect();
            for gk in &mine {
                for dep in &deps[gk] {
                    if !done.contains(dep) && !mine.contains(dep) {
                        return Err(ModuleDiagnostic::new(
                            m_id.clone(),
                            "source.module-init-order",
                            format!(
                                "module `{}` cannot initialize as one unit: `{}` needs `{}.{}` from a module initialized later",
                                m_id.as_str(),
                                gk.1,
                                dep.0.as_str(),
                                dep.1
                            ),
                            globals[gk],
                        ));
                    }
                }
            }
            for gk in mine {
                done.insert(gk);
            }
        }

        Ok(SubgraphInitPlan {
            module_init_order,
            global_init_order,
            visited_modules: visited,
        })
    }

    fn find_style_def(
        &mut self,
        module: &ModuleId,
        name: &str,
        require_pub: bool,
        mod_visiting: &mut BTreeSet<ModuleId>,
    ) -> Option<(ModuleId, StyleDefKind)> {
        if !mod_visiting.insert(module.clone()) {
            return None;
        }
        let tree = match self.ensure_scanned(module) {
            Ok(t) => t.clone(),
            Err(_) => {
                mod_visiting.remove(module);
                return None;
            }
        };
        for item in tree.items.iter().rev() {
            if let TopItemSkeleton::Style(st) = item {
                if st.name == name {
                    mod_visiting.remove(module);
                    if !require_pub || st.is_pub {
                        return Some((module.clone(), st.def.clone()));
                    } else {
                        return None;
                    }
                }
            }
        }
        for u in &tree.uses {
            if require_pub && !u.is_pub {
                continue;
            }
            let Some((target, item_opt)) = self.resolve_use_target(module, u) else {
                continue;
            };
            let orig_name = if let Some(item) = &item_opt {
                let bound = u.alias.as_deref().unwrap_or(item.as_str());
                if bound == name {
                    item.as_str()
                } else {
                    continue;
                }
            } else if u.symbols.is_empty() {
                if u.alias.is_some() {
                    continue;
                }
                name
            } else if let Some(sym) = u.symbols.iter().find(|s| {
                if u.symbols.len() == 1 {
                    u.alias.as_deref().unwrap_or(s.as_str()) == name
                } else {
                    s.as_str() == name
                }
            }) {
                sym.as_str()
            } else {
                continue;
            };
            let cross = target != *module;
            if let Some(found) =
                self.find_style_def(&target, orig_name, require_pub || cross, mod_visiting)
            {
                mod_visiting.remove(module);
                return Some(found);
            }
        }
        mod_visiting.remove(module);
        None
    }

    fn resolve_style_literal_inner(
        &mut self,
        from_module: &ModuleId,
        name: &str,
        visiting: &mut BTreeSet<(ModuleId, String)>,
    ) -> Option<String> {
        if !visiting.insert((from_module.clone(), name.to_string())) {
            return None;
        }
        let (def_mod, def) =
            self.find_style_def(from_module, name, false, &mut BTreeSet::new())?;
        match def {
            StyleDefKind::Literal(lit) => Some(lit),
            StyleDefKind::Alias(target) => {
                self.resolve_style_literal_inner(&def_mod, &target, visiting)
            }
            StyleDefKind::Call { callee, args_text } => {
                let (_, callee_def) =
                    self.find_style_def(&def_mod, &callee, false, &mut BTreeSet::new())?;
                if let StyleDefKind::Template { params, template } = callee_def {
                    instantiate_style_template(&params, &template, &args_text)
                } else {
                    None
                }
            }
            StyleDefKind::Template { .. } | StyleDefKind::Opaque => None,
        }
    }

    /// Lazily resolve a style constant/alias/recipe call visible from `from_module`,
    /// scanning only `from_module` and transitively referenced `use` targets (`G-DEMAND`).
    pub fn resolve_style_literal(&mut self, from_module: &ModuleId, name: &str) -> Option<String> {
        self.resolve_style_literal_inner(from_module, name, &mut BTreeSet::new())
    }

    /// Resolve all local style declarations in `module` into a `name -> "\"...\""` map.
    pub fn resolve_module_styles(&mut self, module: &ModuleId) -> BTreeMap<String, String> {
        let Ok(tree) = self.ensure_scanned(module).cloned() else {
            return BTreeMap::new();
        };
        let mut out = BTreeMap::new();
        for item in &tree.items {
            if let TopItemSkeleton::Style(st) = item {
                if let Some(lit) = self.resolve_style_literal(module, &st.name) {
                    out.insert(st.name.clone(), lit);
                }
            }
        }
        out
    }
}

trait ModuleInputExt {
    fn module_id_clean(&self) -> String;
}

impl ModuleInputExt for PackageModuleInput {
    fn module_id_clean(&self) -> String {
        self.id.clone()
    }
}

fn export_item_meta(
    item: &TopItemSkeleton,
) -> Option<(String, ExportKind, bool, LocalSpan, ContentHash)> {
    Some(match item {
        TopItemSkeleton::Fn(f) => (
            f.name.clone(),
            ExportKind::Fn,
            f.is_pub,
            f.full_span,
            f.header_hash,
        ),
        TopItemSkeleton::Type(t) => (
            t.name.clone(),
            ExportKind::Type,
            t.is_pub,
            t.full_span,
            t.header_hash,
        ),
        TopItemSkeleton::Enum(e) => (
            e.name.clone(),
            ExportKind::Enum,
            e.is_pub,
            e.full_span,
            e.header_hash,
        ),
        TopItemSkeleton::Spec(s) => (
            s.name.clone(),
            ExportKind::Spec,
            s.is_pub,
            s.full_span,
            s.header_hash,
        ),
        TopItemSkeleton::Global(g) => (
            g.name.clone(),
            ExportKind::Global,
            g.is_pub,
            g.span,
            g.content_hash,
        ),
        TopItemSkeleton::Style(s) => (
            s.name.clone(),
            ExportKind::Style,
            s.is_pub,
            s.span,
            s.content_hash,
        ),
        TopItemSkeleton::Store(s) => (
            s.name.clone(),
            ExportKind::Store,
            s.is_pub,
            s.full_span,
            s.header_hash,
        ),
        TopItemSkeleton::Component(c) => (
            c.name.clone(),
            ExportKind::Component,
            c.is_pub,
            c.full_span,
            c.header_hash,
        ),
        TopItemSkeleton::Ext(_) => return None,
    })
}

fn split_top_level_initializer(stmt: &str) -> Option<&str> {
    let bytes = stmt.as_bytes();
    let mut i = 0;
    let mut depth = 0usize;
    let mut in_str = false;
    while i < bytes.len() {
        let b = bytes[i];
        if in_str {
            if b == b'\\' {
                i += 2;
                continue;
            }
            if b == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if b == b'"' {
            in_str = true;
            i += 1;
            continue;
        }
        match b {
            b'(' | b'[' | b'{' => depth += 1,
            b')' | b']' | b'}' => depth = depth.saturating_sub(1),
            b'=' if depth == 0 && bytes.get(i + 1) != Some(&b'=') => {
                return Some(&stmt[i + 1..]);
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn extract_lexical_refs(src: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    let b = src.as_bytes();
    let mut i = 0;
    while i < b.len() {
        // Skip comments and string/char literals cleanly.
        if b[i] == b'/' && b.get(i + 1) == Some(&b'/') {
            i += 2;
            while i < b.len() && b[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if b[i] == b'/' && b.get(i + 1) == Some(&b'*') {
            i += 2;
            while i + 1 < b.len() && !(b[i] == b'*' && b[i + 1] == b'/') {
                i += 1;
            }
            i = (i + 2).min(b.len());
            continue;
        }
        if b[i] == b'"' || b[i] == b'\'' {
            let q = b[i];
            i += 1;
            while i < b.len() {
                if b[i] == b'\\' {
                    i += 2;
                    continue;
                }
                if b[i] == q {
                    i += 1;
                    break;
                }
                i += 1;
            }
            continue;
        }
        if b[i].is_ascii_alphabetic() || b[i] == b'_' {
            let start = i;
            i += 1;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            let first = &src[start..i];
            out.insert(first.to_string());
            if b.get(i) == Some(&b'.') {
                let mut k = i + 1;
                if k < b.len() && (b[k].is_ascii_alphabetic() || b[k] == b'_') {
                    let mstart = k;
                    k += 1;
                    while k < b.len() && (b[k].is_ascii_alphanumeric() || b[k] == b'_') {
                        k += 1;
                    }
                    out.insert(format!("{first}.{}", &src[mstart..k]));
                }
            }
            continue;
        }
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::atom_text::Span;
    use crate::source::cst::FrontBudget;
    use crate::source::packages::binding::bind_packages;

    fn pkg_input(pkg: &str, id: &str, src: &str) -> PackageModuleInput {
        PackageModuleInput {
            package: pkg.into(),
            version: "1.0.0".into(),
            id: id.into(),
            source: src.into(),
            provider: None,
        }
    }

    #[test]
    fn g_demand_lazy_graph_never_scans_unrelated_or_broken_modules() {
        let inputs = vec![
            pkg_input("app", "base", "pub const SEED int = 10\n"),
            pkg_input(
                "app",
                "left",
                "use base.SEED\npub const LEFT int = SEED + 1\n",
            ),
            pkg_input(
                "app",
                "right",
                "use base.SEED\npub const RIGHT int = SEED + 2\n",
            ),
            pkg_input(
                "app",
                "main",
                "use left.LEFT\nuse right.RIGHT\npub const TOTAL int = LEFT + RIGHT\nfn main() int { return TOTAL }\n",
            ),
            // Unrelated module intentionally contains cyclic globals + unclosed brace if scanned.
            pkg_input(
                "app",
                "unused_broken",
                "use broken.MISSING\npub const CYC_A int = CYC_B + 1\npub const CYC_B int = CYC_A + 1\n",
            ),
        ];

        let mut graph = LazyPackageGraph::new(inputs);
        assert!(
            graph.scanned_modules().is_empty(),
            "constructor must be strictly zero-scan"
        );

        let plan = graph
            .init_plan_for(&ModuleId::new("app", "main"), &BTreeSet::new())
            .expect("diamond subgraph init plan succeeds without touching unrelated module");

        let scanned: BTreeSet<String> = graph
            .scanned_modules()
            .into_iter()
            .map(|m| m.0)
            .collect();
        assert_eq!(
            scanned,
            ["app::base", "app::left", "app::main", "app::right"]
                .into_iter()
                .map(str::to_string)
                .collect(),
            "unused_broken must stay completely unscanned"
        );

        let order: Vec<&str> = plan.module_init_order.iter().map(|m| m.as_str()).collect();
        assert_eq!(order, ["app::base", "app::left", "app::right", "app::main"]);

        // Visiting again with `base` and `left` already initialized skips them on demand.
        let already: BTreeSet<ModuleId> = [ModuleId::new("app", "base"), ModuleId::new("app", "left")]
            .into_iter()
            .collect();
        let mut graph2 = LazyPackageGraph::from_modules([
            ("app".into(), "base".into(), "pub const SEED int = 10\n".into()),
            (
                "app".into(),
                "left".into(),
                "use base.SEED\npub const LEFT int = SEED + 1\n".into(),
            ),
            (
                "app".into(),
                "main".into(),
                "use left.LEFT\nconst LOCAL int = 5\nfn main() int { return LOCAL }\n".into(),
            ),
        ]);
        let plan2 = graph2
            .init_plan_for(&ModuleId::new("app", "main"), &already)
            .expect("skip already initialized");
        assert_eq!(
            plan2.visited_modules,
            [ModuleId::new("app", "main")].into_iter().collect()
        );
        assert_eq!(plan2.module_init_order, vec![ModuleId::new("app", "main")]);
    }

    #[test]
    fn g_ord_package_input_order_independence() {
        let m_base = pkg_input("app", "base", "pub const SEED int = 7\n");
        let m_a = pkg_input("app", "a", "use base.SEED\npub const AV int = SEED + 1\n");
        let m_b = pkg_input("app", "b", "use base.SEED\npub const BV int = SEED + 2\n");
        let m_main = pkg_input(
            "app",
            "main",
            "use a.AV\nuse b.BV\nconst OUT int = AV + BV\nfn main() int { return OUT }\n",
        );

        let mut g1 = LazyPackageGraph::new(vec![m_base.clone(), m_a.clone(), m_b.clone(), m_main.clone()]);
        let mut g2 = LazyPackageGraph::new(vec![m_main, m_b, m_a, m_base]);

        let p1 = g1
            .init_plan_for(&ModuleId::new("app", "main"), &BTreeSet::new())
            .expect("plan1");
        let p2 = g2
            .init_plan_for(&ModuleId::new("app", "main"), &BTreeSet::new())
            .expect("plan2");
        assert_eq!(p1, p2);
    }

    #[test]
    fn native_module_span_for_init_cycle_without_offset_shifting() {
        let m_a = pkg_input(
            "app",
            "a",
            "// lead\nuse b.B\npub const A int = B + 1\nfn main() int { return A }\n",
        );
        let m_b = pkg_input("app", "b", "use a.A\npub const B int = A + 1\n");
        let a_src = m_a.source.clone();

        let mut graph = LazyPackageGraph::new(vec![m_a, m_b]);
        let err = graph
            .init_plan_for(&ModuleId::new("app", "a"), &BTreeSet::new())
            .expect_err("init cycle must fail natively");
        assert_eq!(err.diagnostic.code, "source.module-init-cycle");
        assert_eq!(err.location.module, ModuleId::new("app", "a"));
        assert!(
            err.location.span.slice(&a_src).contains("const A int = B + 1"),
            "native LocalSpan must slice original source without flat shifting: `{}`",
            err.location.span.slice(&a_src)
        );
    }

    #[test]
    fn g_eq_init_order_and_locate_module_span_parity_with_bind_packages() {
        let base_src = "pub const SEED int = 10\n";
        let mid_src = "use base.SEED\npub const MID int = SEED * 2\n";
        let main_src = "use mid.MID\nconst FINAL int = MID + 1\nfn main() int { return FINAL }\n";
        let inputs = vec![
            pkg_input("app", "base", base_src),
            pkg_input("app", "mid", mid_src),
            pkg_input("app", "main", main_src),
        ];

        let bound = bind_packages(
            &inputs,
            "app::main",
            &["ac.source.modules.packages/v1".into()],
            FrontBudget::WORK_OWNED_64MIB,
        )
        .expect("bind_packages");
        let mut graph = LazyPackageGraph::new(inputs);
        let plan = graph
            .init_plan_for(&ModuleId::new("app", "main"), &BTreeSet::new())
            .expect("lazy plan");

        let plan_modules: Vec<&str> = plan.module_init_order.iter().map(|m| m.as_str()).collect();
        assert_eq!(plan_modules, bound.module_init_order);

        let bound_global_names: Vec<(String, String)> = bound
            .init_order
            .iter()
            .map(|sym| {
                let g = &bound.globals[sym];
                (unit_key(&g.package, &g.module), g.name.clone())
            })
            .collect();
        let plan_global_names: Vec<(String, String)> = plan
            .global_init_order
            .iter()
            .map(|(m, n)| (m.as_str().to_string(), n.clone()))
            .collect();
        assert_eq!(plan_global_names, bound_global_names);

        // Verify `BoundPackages::locate_module_span` maps flat diagnostic back into native `(ModuleId, LocalSpan)`.
        let mid_start = bound.segment_start("app::mid").expect("mid offset");
        let flat_diag = Diagnostic::new(
            Stage::Bind,
            "source.probe",
            "probe",
            Span {
                start: mid_start + 4,
                end: mid_start + 8,
            },
        );
        let mspan = bound.locate_module_span(&flat_diag);
        assert_eq!(mspan.module, ModuleId::new("app", "mid"));
        assert_eq!(mspan.span.slice(mid_src), &mid_src[4..8]);
    }

    #[test]
    fn sp3c_lazy_package_graph_resolves_styles_across_modules_without_scanning_unrelated() {
        let stylekit_base = pkg_input(
            "stylekit",
            "base",
            r#"
pub style base_card = "rounded border"
pub style badge(cls str = "hover:bg-blue-500") = "px-2 {cls}"
"#,
        );
        let stylekit = pkg_input(
            "stylekit",
            "styles",
            r#"
use stylekit.base: base_card, badge
pub style alias_card = base_card
pub style heading(size: str = "lg", weight str = "bold") = "text-{size} font-{weight}"
pub style chip = badge
style secret_style = "hidden"
"#,
        );
        let unused = pkg_input(
            "app",
            "unused",
            "style never_touched = \"bg-red-500\"\nfn broken(\n",
        );
        let main = pkg_input(
            "app",
            "main",
            r#"
use stylekit.styles: alias_card, heading, secret_style
use stylekit.base: badge
style card = alias_card
style hero_title = heading(size: "2xl", weight: "hover:font-bold")
style hover_pos = badge("hover:bg-sky-500")
style hover_default = badge()
style bad_cycle_a = bad_cycle_b
style bad_cycle_b = bad_cycle_a
style try_secret = secret_style
"#,
        );
        let mut graph = LazyPackageGraph::new(vec![stylekit_base, stylekit, unused, main]);
        let main_id = ModuleId::new("app", "main");

        assert_eq!(
            graph.resolve_style_literal(&main_id, "card").as_deref(),
            Some("\"rounded border\"")
        );
        assert_eq!(
            graph.resolve_style_literal(&main_id, "hero_title").as_deref(),
            Some("\"text-2xl font-hover:font-bold\"")
        );
        assert_eq!(
            graph.resolve_style_literal(&main_id, "hover_pos").as_deref(),
            Some("\"px-2 hover:bg-sky-500\"")
        );
        assert_eq!(
            graph.resolve_style_literal(&main_id, "hover_default").as_deref(),
            Some("\"px-2 hover:bg-blue-500\"")
        );
        assert_eq!(graph.resolve_style_literal(&main_id, "try_secret"), None);
        assert_eq!(graph.resolve_style_literal(&main_id, "bad_cycle_a"), None);

        let resolved = graph.resolve_module_styles(&main_id);
        assert_eq!(resolved.get("card").map(String::as_str), Some("\"rounded border\""));
        assert_eq!(
            resolved.get("hero_title").map(String::as_str),
            Some("\"text-2xl font-hover:font-bold\"")
        );
        assert_eq!(
            resolved.get("hover_pos").map(String::as_str),
            Some("\"px-2 hover:bg-sky-500\"")
        );
        assert!(!resolved.contains_key("try_secret"));

        // `app::unused` must remain unscanned (`G-DEMAND`) even though it has syntax errors!
        assert!(
            !graph.scanned_modules().contains(&ModuleId::new("app", "unused")),
            "unrelated module must stay unscanned: {:?}",
            graph.scanned_modules()
        );
    }
}
