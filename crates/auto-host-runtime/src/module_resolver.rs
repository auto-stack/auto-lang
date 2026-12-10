//! Neutral module path and filesystem resolver types extracted from
//! `auto-ast::ast::module_path` and `auto-lang-core::resolver` (PLAN-1319)
//! so package managers (`auto-man-runtime`) have zero `auto-ast`/`auto-lang-core` dependency.

use auto_val::AutoStr;
use std::path::PathBuf;

/// The prefix of a module path
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub enum PathPrefix {
    /// No prefix - same directory: `use db`
    None,
    /// `super.` prefix - parent directory: `use super.db`
    Super(usize),
    /// `pac.` prefix - package root: `use pac.db`
    Pac,
    /// Dependency name - from declared dep: `use database.connection`
    Dep(AutoStr),
}

/// A fully parsed module path
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize, PartialEq)]
pub struct ModulePath {
    pub prefix: PathPrefix,
    pub segments: Vec<AutoStr>,
    pub items: Vec<AutoStr>,
}

impl ModulePath {
    pub fn new(prefix: PathPrefix, segments: Vec<AutoStr>, items: Vec<AutoStr>) -> Self {
        Self {
            prefix,
            segments,
            items,
        }
    }

    pub fn local(segments: Vec<AutoStr>) -> Self {
        Self::new(PathPrefix::None, segments, Vec::new())
    }

    pub fn super_path(segments: Vec<AutoStr>) -> Self {
        Self::new(PathPrefix::Super(1), segments, Vec::new())
    }

    pub fn pac(segments: Vec<AutoStr>) -> Self {
        Self::new(PathPrefix::Pac, segments, Vec::new())
    }

    pub fn dep(dep_name: AutoStr, segments: Vec<AutoStr>) -> Self {
        Self::new(PathPrefix::Dep(dep_name), segments, Vec::new())
    }

    pub fn with_items(mut self, items: Vec<AutoStr>) -> Self {
        self.items = items;
        self
    }

    pub fn display(&self) -> String {
        let mut result = String::new();
        match &self.prefix {
            PathPrefix::None => {}
            PathPrefix::Super(count) => match count {
                1 => result.push_str("super."),
                2 => result.push_str("super2."),
                3 => result.push_str("super3."),
                4 => result.push_str("super4."),
                _ => {
                    for _ in 0..*count {
                        result.push_str("super.");
                    }
                }
            },
            PathPrefix::Pac => result.push_str("pac."),
            PathPrefix::Dep(name) => {
                result.push_str(name.as_str());
                result.push('.');
            }
        }
        result.push_str(&self.segments.join("."));
        result
    }
}

impl std::fmt::Display for ModulePath {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.display())
    }
}

/// Trait for resolving AutoLang module imports to file paths
pub trait ModuleResolver: Send + Sync {
    fn resolve(&self, module_name: &str) -> Result<PathBuf, String>;
    fn get_std_root(&self) -> PathBuf;

    fn exists(&self, module_name: &str) -> bool {
        self.resolve(module_name)
            .map(|p| p.as_path().exists())
            .unwrap_or(false)
    }

    fn search_paths(&self) -> Vec<PathBuf> {
        vec![self.get_std_root()]
    }
}

/// Simple filesystem-based resolver for local development
#[derive(Debug, Clone)]
pub struct FilesystemResolver {
    std_root: PathBuf,
    search_paths: Vec<PathBuf>,
}

impl FilesystemResolver {
    pub fn new(std_root: PathBuf) -> Self {
        Self {
            std_root,
            search_paths: Vec::new(),
        }
    }

    pub fn add_search_path(&mut self, path: PathBuf) {
        self.search_paths.push(path);
    }

    pub fn with_package_root(package_root: PathBuf) -> Self {
        Self {
            std_root: PathBuf::from("stdlib/auto"),
            search_paths: vec![package_root],
        }
    }

    pub fn resolve_with_prefix(
        &self,
        module_path: &ModulePath,
        current_file: PathBuf,
    ) -> Result<PathBuf, String> {
        let segments = &module_path.segments;

        match &module_path.prefix {
            PathPrefix::Pac => {
                for search_path in &self.search_paths {
                    let result = self.find_module(search_path, segments)?;
                    if result.exists() {
                        return Ok(result);
                    }
                }
                Err(format!("Module not found: {}", module_path.display()))
            }
            PathPrefix::Super(count) => {
                let mut current_dir = current_file
                    .parent()
                    .ok_or("Cannot resolve super: current file has no parent directory")?
                    .to_path_buf();

                for i in 0..*count {
                    let is_at_root = self.search_paths.iter().any(|p| current_dir == *p);
                    if is_at_root {
                        return Err(format!(
                            "Cannot use 'super' at package root level (level {} of {}).\n\
                             \n\
                             Current directory '{}' is already at the package root.\n\
                             Use 'pac.' prefix to import from the package root instead:\n\
                             \n\
                             use pac.{}",
                            i + 1,
                            count,
                            current_dir.display(),
                            segments
                                .iter()
                                .map(|s| s.as_str())
                                .collect::<Vec<_>>()
                                .join(".")
                        ));
                    }

                    current_dir = current_dir
                        .parent()
                        .ok_or_else(|| {
                            format!(
                                "Cannot resolve super: no parent directory above '{}'",
                                current_dir.display()
                            )
                        })?
                        .to_path_buf();
                }

                self.find_module(&current_dir, segments)
            }
            PathPrefix::None => {
                let current_dir = current_file
                    .parent()
                    .ok_or("Cannot resolve: current file has no parent directory")?;
                self.find_module(current_dir, segments)
            }
            PathPrefix::Dep(dep_name) => Err(format!(
                "Dependency resolution not yet implemented: {}",
                dep_name
            )),
        }
    }

    fn find_module(
        &self,
        base_dir: &std::path::Path,
        segments: &[AutoStr],
    ) -> Result<PathBuf, String> {
        let mut module_path = base_dir.to_path_buf();
        for segment in segments {
            module_path.push(segment.as_str());
        }

        let file_module = module_path.with_extension("at");
        if file_module.exists() {
            let dir_module = module_path.join("mod.at");
            if dir_module.exists() {
                return Err(format!(
                    "Ambiguous module '{}' - both '{}' and '{}' exist",
                    segments
                        .iter()
                        .map(|s| s.as_str())
                        .collect::<Vec<_>>()
                        .join("."),
                    file_module.display(),
                    dir_module.display()
                ));
            }
            return Ok(file_module);
        }

        let dir_module = module_path.join("mod.at");
        if dir_module.exists() {
            return Ok(dir_module);
        }

        let segment_strs: Vec<&str> = segments.iter().map(|s| s.as_str()).collect();
        Err(format!(
            "Module '{}' not found.\n\
             \n\
             Searched locations:\n\
             - {} (file module)\n\
             - {} (directory module)\n\
             \n\
             Make sure the file exists with .at extension or has a mod.at file.",
            segment_strs.join("."),
            file_module.display(),
            dir_module.display()
        ))
    }
}

impl ModuleResolver for FilesystemResolver {
    fn resolve(&self, module_name: &str) -> Result<PathBuf, String> {
        if let Some(rest) = module_name.strip_prefix("std.") {
            return Ok(self.std_root.join(format!("{}.at", rest)));
        }

        if module_name.starts_with("./") || module_name.starts_with("../") {
            return Ok(PathBuf::from(module_name));
        }

        for search_path in &self.search_paths {
            let module_path = search_path.join(module_name).with_extension("at");
            if module_path.exists() {
                return Ok(module_path);
            }

            let package_path = search_path.join(module_name).join("package.at");
            if package_path.exists() {
                return Ok(package_path);
            }
        }

        Err(format!("Module not found: {}", module_name))
    }

    fn get_std_root(&self) -> PathBuf {
        self.std_root.clone()
    }

    fn search_paths(&self) -> Vec<PathBuf> {
        let mut paths = self.search_paths.clone();
        paths.push(self.std_root.clone());
        paths
    }
}
