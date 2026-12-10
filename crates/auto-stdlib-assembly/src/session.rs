//! Standalone assembly resolution session decoupled from legacy `CompileSession`
//! and `TypeStore` (PLAN-1319).

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use auto_diagnostics::error::{AutoError, AutoResult};

use super::model::{fnv1a64, AssemblyContext, AssemblyTarget, LayerSelection};
use super::plan::AssemblyPlan;
use super::reference::ReferenceProof;
use super::surface::{scan_uses, UseStatement};

/// Lightweight session tracking `use` layer selections for stdlib assembly
/// inspection, CLI manifest freezing, and web/man API freshness checks.
#[derive(Debug, Clone, Default)]
pub struct AssemblySession {
    pub assembly: AssemblyContext,
    pub source_dirs: Vec<PathBuf>,
    pub layer_selections: Vec<LayerSelection>,
    pub assembly_references: Vec<ReferenceProof>,
    stdlib_root: Option<String>,
}

impl AssemblySession {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn set_assembly_target(&mut self, target: AssemblyTarget) -> AutoResult<()> {
        if self.assembly.target != target && !self.layer_selections.is_empty() {
            return Err(AutoError::Msg(format!(
                "session_target_mismatch: assembly target changed from {:?} to {:?} after loading modules; rebuild the AssemblySession",
                self.assembly.target, target
            )));
        }
        self.assembly.target = target;
        Ok(())
    }

    pub fn add_source_dir(&mut self, dir: PathBuf) {
        if !self.source_dirs.contains(&dir) {
            self.source_dirs.push(dir);
        }
    }

    pub fn resolve_uses(&mut self, source: &str) -> AutoResult<usize> {
        let mut active_resolving = HashSet::new();
        self.resolve_uses_inner(source, &mut active_resolving)
    }

    fn resolve_uses_inner(
        &mut self,
        source: &str,
        active_resolving: &mut HashSet<PathBuf>,
    ) -> AutoResult<usize> {
        let use_statements = scan_uses(source);
        let mut loaded_count = 0usize;
        for use_stmt in &use_statements {
            if use_stmt.is_c_import || use_stmt.is_rust_import || use_stmt.is_python_import {
                continue;
            }
            self.load_module(use_stmt, active_resolving)?;
            loaded_count += 1;
        }
        Ok(loaded_count)
    }

    fn load_module(
        &mut self,
        use_stmt: &UseStatement,
        active_resolving: &mut HashSet<PathBuf>,
    ) -> AutoResult<()> {
        let (module_path, parent_dirs) = resolve_parent_prefix(&use_stmt.module);
        let extensions = [".at", ".au", ".auto"];
        let stdlib_base = super::loader::repo_stdlib_root()?;

        if module_path.starts_with("auto/") {
            let root_key = stdlib_base.to_string_lossy().to_string();
            if self.stdlib_root.is_none() {
                self.stdlib_root = Some(root_key);
            } else if self.stdlib_root.as_deref() != Some(root_key.as_str()) {
                return Err(AutoError::Msg(format!(
                    "session_target_mismatch: stdlib root changed from `{}` to `{}` under an active session",
                    self.stdlib_root.as_deref().unwrap_or(""),
                    root_key
                )));
            }
        }

        let mut found_path: Option<PathBuf> = None;
        for ext in &extensions {
            let rel = Path::new(&module_path).with_extension(&ext[1..]);
            if rel.exists() {
                found_path = Some(rel);
                break;
            }
            let stdlib_rel = module_path.strip_prefix("auto/").unwrap_or(&module_path);
            let stdlib_path = stdlib_base.join(stdlib_rel).with_extension(&ext[1..]);
            if stdlib_path.exists() {
                found_path = Some(stdlib_path);
                break;
            }
        }

        if found_path.is_none()
            && self.assembly.target == AssemblyTarget::C
            && module_path.starts_with("c/")
        {
            let candidate = stdlib_base
                .parent()
                .map(|stdlib_root| stdlib_root.join(&module_path))
                .map(|path| path.with_extension(&self.assembly.target.context_extension()[1..]));
            if let Some(path) = candidate.filter(|p| p.is_file()) {
                found_path = Some(path);
            }
        }

        if found_path.is_none() {
            for ext in &extensions {
                let dir_mod = Path::new(&module_path).join(format!("mod{ext}"));
                if dir_mod.exists() {
                    found_path = Some(dir_mod);
                    break;
                }
                let stdlib_rel = module_path.strip_prefix("auto/").unwrap_or(&module_path);
                let stdlib_dir_mod = stdlib_base.join(stdlib_rel).join(format!("mod{ext}"));
                if stdlib_dir_mod.exists() {
                    found_path = Some(stdlib_dir_mod);
                    break;
                }
            }
        }

        if found_path.is_none() {
            let mut search_dirs: Vec<&Path> = self.source_dirs.iter().map(PathBuf::as_path).collect();
            for pd in &parent_dirs {
                if !search_dirs.iter().any(|d| *d == pd) {
                    search_dirs.push(pd);
                }
            }
            for ext in &extensions {
                for src_dir in &search_dirs {
                    let path = src_dir.join(format!("{module_path}{ext}"));
                    if path.exists() {
                        found_path = Some(path);
                        break;
                    }
                    let dir_mod = src_dir.join(&module_path).join(format!("mod{ext}"));
                    if dir_mod.exists() {
                        found_path = Some(dir_mod);
                        break;
                    }
                }
                if found_path.is_some() {
                    break;
                }
            }
        }

        let root_path = found_path.ok_or_else(|| {
            AutoError::Msg(format!(
                "Module not found: {} (module_path={module_path}, parent_dirs={parent_dirs:?})",
                use_stmt.module
            ))
        })?;
        let canonical = root_path
            .canonicalize()
            .unwrap_or_else(|_| root_path.clone());
        let resolved_key = canonical.to_string_lossy().to_string();
        if let Some(previous) = self
            .layer_selections
            .iter()
            .find(|s| s.module == use_stmt.module)
        {
            let previous_key = Path::new(&previous.public_file)
                .canonicalize()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|_| previous.public_file.clone());
            if previous_key != resolved_key || previous.target != self.assembly.target {
                return Err(AutoError::Msg(format!(
                    "session_target_mismatch: sources or target of `{}` changed; rebuild the AssemblySession",
                    use_stmt.module
                )));
            }
            return Ok(());
        }
        if !active_resolving.insert(canonical.clone()) {
            return Ok(());
        }

        if let Some(parent) = root_path.parent() {
            let abs_parent = if parent.as_os_str().is_empty() {
                PathBuf::from(".")
            } else {
                std::fs::canonicalize(parent).unwrap_or_else(|_| parent.to_path_buf())
            };
            self.add_source_dir(abs_parent);
        }

        let assembly_plan = AssemblyPlan::from_resolved(&use_stmt.module, &root_path, self.assembly)?;
        let module_source = assembly_plan.source.clone();
        let merged_context = assembly_plan
            .target_path
            .as_ref()
            .zip(assembly_plan.boundary)
            .map(|(p, b)| (p.clone(), b));

        self.resolve_uses_inner(&module_source, active_resolving)?;
        active_resolving.remove(&canonical);

        let mut candidates = Vec::new();
        for ext in [".vm.at", ".rs.at", ".c.at"] {
            let file_name = root_path.file_name().unwrap().to_str().unwrap();
            let cand = root_path.with_file_name(format!(
                "{}{ext}",
                file_name.strip_suffix(".at").unwrap_or(file_name)
            ));
            if cand.exists() {
                let selected = merged_context
                    .as_ref()
                    .map(|(p, _)| p.canonicalize().ok() == cand.canonicalize().ok())
                    .unwrap_or(false);
                if !selected {
                    candidates.push(cand.to_string_lossy().to_string());
                }
            }
        }
        self.layer_selections.push(LayerSelection {
            module: use_stmt.module.clone(),
            target: self.assembly.target,
            public_file: root_path.to_string_lossy().to_string(),
            context_file: merged_context.as_ref().map(|(p, _)| p.to_string_lossy().to_string()),
            candidate_files: candidates,
            context_byte_boundary: merged_context.as_ref().map(|(_, b)| *b),
            public_hash: fnv1a64(
                merged_context
                    .as_ref()
                    .map(|(_, b)| &module_source[..b - 1])
                    .unwrap_or(&module_source),
            ),
            context_hash: merged_context
                .as_ref()
                .map(|(_, b)| fnv1a64(&module_source[*b..])),
            source: module_source,
        });

        Ok(())
    }
}

fn resolve_parent_prefix(module: &str) -> (String, Vec<PathBuf>) {
    let mut parts: Vec<&str> = module.split('.').collect();
    let mut super_count = 0usize;
    while parts.first().copied() == Some("super") {
        parts.remove(0);
        super_count += 1;
    }
    let rel = parts.join("/");
    let mut parent_dirs = Vec::new();
    if super_count > 0 {
        if let Ok(mut cur) = std::env::current_dir() {
            for _ in 0..super_count {
                if let Some(p) = cur.parent() {
                    cur = p.to_path_buf();
                }
            }
            parent_dirs.push(cur);
        }
    }
    (rel, parent_dirs)
}
