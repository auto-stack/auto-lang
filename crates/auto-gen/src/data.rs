use auto_gen_core::{GenError, GenResult};
use auto_lang_ace_host::template::TemplateValue;
use auto_lang_core::atom::{Atom, AtomReader};
use std::path::PathBuf;

/// Data source for the code generator
#[derive(Clone)]
pub enum DataSource {
    AutoFile(PathBuf),
    AutoCode(String),
    Atom(Atom),
}

/// Loaded data with extracted ACE template bindings
pub struct LoadedData {
    pub atom: Option<Atom>,
    pub bindings: Vec<(String, TemplateValue)>,
}

/// Loads data from various sources
pub struct DataLoader {
    /// Library search paths reserved for future `use` resolution.
    lib_paths: Vec<PathBuf>,
}

impl DataLoader {
    pub fn new() -> Self {
        Self {
            lib_paths: Vec::new(),
        }
    }

    pub fn set_lib_paths(&mut self, paths: Vec<PathBuf>) {
        self.lib_paths = paths;
    }

    /// Add a single library search path for `use` statements
    ///
    /// # Example
    /// ```
    /// use auto_gen::DataLoader;
    /// let mut loader = DataLoader::new();
    /// loader.add_lib_path("./data/libs");
    /// loader.add_lib_path("/usr/local/my_modules");
    /// ```
    pub fn add_lib_path(&mut self, path: impl Into<PathBuf>) {
        self.lib_paths.push(path.into());
    }

    /// Get current library search paths
    pub fn lib_paths(&self) -> &[PathBuf] {
        &self.lib_paths
    }

    pub fn load(&self, source: DataSource) -> GenResult<LoadedData> {
        match source {
            DataSource::Atom(atom) => {
                let bindings = crate::ace_template::atom_to_bindings(&atom)?;
                Ok(LoadedData {
                    atom: Some(atom),
                    bindings,
                })
            }
            DataSource::AutoFile(path) => {
                let code = std::fs::read_to_string(&path).map_err(|e| GenError::DataLoadError {
                    path: path.clone(),
                    reason: e.to_string(),
                })?;
                self.parse_auto_to_data(&code, path)
            }
            DataSource::AutoCode(code) => self.parse_auto_to_data(&code, PathBuf::from("<code>")),
        }
    }

    fn parse_auto_to_data(&self, code: &str, _path: PathBuf) -> GenResult<LoadedData> {
        let atom = AtomReader::new()
            .parse(code)
            .map_err(|e| GenError::Other(format!("Eval error: {e}")))?;
        let bindings = crate::ace_template::atom_to_bindings(&atom)?;
        Ok(LoadedData {
            atom: Some(atom),
            bindings,
        })
    }
}

impl Default for DataLoader {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use auto_val::Value;

    #[test]
    fn test_load_atom() {
        let loader = DataLoader::new();
        let atom = Atom::assemble(vec![Value::pair("test", 123)]).unwrap();
        let result = loader.load(DataSource::Atom(atom));
        assert!(result.is_ok());
    }

    #[test]
    fn test_load_auto_code() {
        let loader = DataLoader::new();
        let code = r#"
let x = 42
let y = "hello"
"#;
        let result = loader.load(DataSource::AutoCode(code.to_string()));
        assert!(result.is_ok());
    }
}
