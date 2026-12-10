//! ACE-backed configuration document API (`AutoConfig`, `AutoConfigReader`,
//! `external_backend_dir`, `resolve_back_api`) and `BackendType`/`BackendConfig`
//! re-exports from `auto-host-runtime` (PLAN-1319).
//!
//! Notice: `AutoConfig::from_code` routes scalar requests through the host ACE
//! executor (`auto_host_runtime::eval_config_with_ace`) and falls back to the
//! standalone `config_surface` evaluator when the host bridge is unregistered
//! (e.g. unit tests without `auto-lang-ace-host`) or when `args` carries
//! non-scalar values.

pub use auto_host_runtime::config::{resolve_local_back_api, BackendConfig, BackendType};

use auto_host_runtime::ace_config::{
    AceConfigOutcome, AceConfigReport, AceConfigRequest, ConfigContext, ConfigEngineChoice,
    ConfigEvalLimits, ConfigValue,
};
use auto_host_runtime::{eval_config_with_ace, AutoError, AutoResult};
use auto_val::{AutoPath, AutoStr, Node, Obj, Value};
use std::path::{Path, PathBuf};

pub struct AutoConfigReader {
    args: Obj,
}

impl Default for AutoConfigReader {
    fn default() -> Self {
        Self::new()
    }
}

impl AutoConfigReader {
    pub fn new() -> Self {
        Self { args: Obj::new() }
    }

    pub fn skip_check(self) -> Self {
        self
    }

    pub fn args(mut self, args: &Obj) -> Self {
        self.args = args.clone();
        self
    }

    pub fn parse(&mut self, code: impl Into<AutoStr>) -> AutoResult<AutoConfig> {
        AutoConfig::from_code(code.into(), &self.args)
    }

    pub fn read(&mut self, path: impl Into<PathBuf>) -> AutoResult<AutoConfig> {
        let path = path.into();
        let content = std::fs::read_to_string(&path).map_err(|e| {
            format!(
                "Failed to read config file {}: {}",
                path.to_str().unwrap_or_default(),
                e
            )
        })?;
        self.parse(content)
    }
}

fn is_ace_scalar(value: &Value) -> bool {
    matches!(
        value,
        Value::Bool(_)
            | Value::Char(_)
            | Value::Str(_)
            | Value::String(_)
            | Value::Int(_)
            | Value::Uint(_)
            | Value::I8(_)
            | Value::U8(_)
            | Value::Byte(_)
            | Value::I64(_)
            | Value::USize(_)
    )
}

pub struct AutoConfig {
    pub code: String,
    pub root: Node,
    pub args: Obj,
}

impl AutoConfig {
    pub fn read(path: &Path) -> AutoResult<Self> {
        Self::from_file(path, &Obj::default())
    }

    pub fn from_file(path: &Path, args: &Obj) -> AutoResult<Self> {
        let content = std::fs::read_to_string(path).map_err(|e| {
            format!(
                "Failed to read config file {}: {}",
                path.to_str().unwrap_or_default(),
                e
            )
        })?;
        Self::from_code_with_path(content, args, &path.display().to_string())
    }

    pub fn new(code: impl Into<String>) -> AutoResult<Self> {
        Self::from_code(code, &Obj::new())
    }

    pub fn save(&mut self, path: &AutoPath) -> AutoResult<()> {
        let contents = self.root.contents();
        std::fs::write(path.path(), contents.join("\n"))
            .map_err(|e| format!("Failed to write file: {}", e))?;
        Ok(())
    }

    pub fn from_code(code: impl Into<String>, args: &Obj) -> AutoResult<Self> {
        Self::from_code_with_path(code.into(), args, "<config>")
    }

    fn from_code_with_path(code: String, args: &Obj, virtual_path: &str) -> AutoResult<Self> {
        if args.iter().all(|(_, v)| is_ace_scalar(v)) {
            let context = config_context_from_args(args)?;
            let request = AceConfigRequest {
                source: code.as_str(),
                virtual_path,
                context: &context,
                limits: ConfigEvalLimits::default(),
                cancel: None,
            };
            let report = eval_config_with_ace(&request);
            match &report.outcome {
                AceConfigOutcome::HostFailure { code: err_code, .. }
                    if err_code == "ace.host/executor-unregistered" => {}
                _ => return Self::project_ace_report(code, args, report),
            }
        }
        Self::from_code_surface(code, args)
    }

    /// Parse a configuration document with an explicit engine choice.
    pub fn from_code_with_engine(
        code: impl Into<String>,
        args: &Obj,
        engine: ConfigEngineChoice,
    ) -> AutoResult<Self> {
        let code = code.into();
        match engine {
            ConfigEngineChoice::AceAv => Self::from_code_ace(code, args, "<config>"),
        }
    }

    /// Read and parse a configuration file with an explicit engine choice.
    pub fn from_file_with_engine(
        path: &Path,
        args: &Obj,
        engine: ConfigEngineChoice,
    ) -> AutoResult<Self> {
        match engine {
            ConfigEngineChoice::AceAv => {
                let code = std::fs::read_to_string(path).map_err(|e| {
                    format!("Failed to read config file {}: {}", path.display(), e)
                })?;
                Self::from_code_ace(code, args, &path.display().to_string())
            }
        }
    }

    fn from_code_surface(code: String, args: &Obj) -> AutoResult<Self> {
        let root = crate::config_surface::eval_config_surface(&code, args)?;
        Ok(Self {
            code,
            root,
            args: args.clone(),
        })
    }

    fn from_code_ace(code: String, args: &Obj, virtual_path: &str) -> AutoResult<Self> {
        let context = config_context_from_args(args)?;
        let request = AceConfigRequest {
            source: code.as_str(),
            virtual_path,
            context: &context,
            limits: ConfigEvalLimits::default(),
            cancel: None,
        };
        let report = eval_config_with_ace(&request);
        Self::project_ace_report(code, args, report)
    }

    fn project_ace_report(
        code: String,
        args: &Obj,
        report: AceConfigReport,
    ) -> AutoResult<Self> {
        match report.outcome {
            AceConfigOutcome::Success { document, .. } => {
                let root = document.to_auto_val_node().map_err(|e| {
                    AutoError::Msg(format!("configuration projection failed: {e}"))
                })?;
                Ok(Self {
                    code,
                    root,
                    args: args.clone(),
                })
            }
            AceConfigOutcome::Diagnostic {
                stage, code, message, ..
            } => Err(AutoError::Msg(format!(
                "ace.diagnostic/{stage}/{code}: {message}"
            ))),
            AceConfigOutcome::Denied { code, message } => {
                Err(AutoError::Msg(format!("{code}: {message}")))
            }
            AceConfigOutcome::ResourceDenied { kind, message } => {
                Err(AutoError::Msg(format!("ace.resource/{kind}: {message}")))
            }
            AceConfigOutcome::Cancelled => Err(AutoError::Msg(
                "ace.config/cancelled: the configuration evaluation observed cancellation"
                    .to_string(),
            )),
            AceConfigOutcome::HostFailure { code, message } => {
                Err(AutoError::Msg(format!("{code}: {message}")))
            }
        }
    }

    pub fn name(&self) -> AutoStr {
        self.root.get_prop("name").to_astr()
    }

    pub fn version(&self) -> AutoStr {
        self.root.get_prop("version").to_astr()
    }

    pub fn to_xml(&self) -> AutoStr {
        AutoStr::new()
    }
}

fn config_context_from_args(args: &Obj) -> AutoResult<ConfigContext> {
    let mut context = ConfigContext::empty();
    for (key, value) in args.iter() {
        let name = key
            .name()
            .map(|n| n.to_string())
            .unwrap_or_else(|| format!("{key:?}"));
        context.args.push((name, config_value_from_auto_val(value)?));
    }
    Ok(context)
}

fn config_value_from_auto_val(value: &Value) -> AutoResult<ConfigValue> {
    Ok(match value {
        Value::Nil => ConfigValue::Null,
        Value::Bool(v) => ConfigValue::Bool(*v),
        Value::Byte(v) => ConfigValue::U64(*v as u64),
        Value::U8(v) => ConfigValue::U64(*v as u64),
        Value::I8(v) => ConfigValue::I64(*v as i64),
        Value::Int(v) => ConfigValue::I64(*v as i64),
        Value::Uint(v) => ConfigValue::U64(*v as u64),
        Value::USize(v) => ConfigValue::U64(*v as u64),
        Value::I64(v) => ConfigValue::I64(*v),
        Value::Float(v) | Value::Double(v) => ConfigValue::f64(*v),
        Value::Char(c) => ConfigValue::Char(*c),
        Value::Str(s) => ConfigValue::Text(s.as_str().to_string()),
        Value::String(s) => ConfigValue::Text(s.as_str().to_string()),
        Value::Array(items) | Value::Block(items) => {
            let mut out = Vec::with_capacity(items.len());
            for item in items.iter() {
                out.push(config_value_from_auto_val(item)?);
            }
            ConfigValue::List(out)
        }
        Value::Obj(obj) => {
            let mut entries = Vec::with_capacity(obj.len());
            for (key, item) in obj.iter() {
                let name = key
                    .name()
                    .map(|n| n.to_string())
                    .unwrap_or_else(|| format!("{key:?}"));
                entries.push((name, config_value_from_auto_val(item)?));
            }
            ConfigValue::Object(entries)
        }
        other => {
            return Err(AutoError::Msg(format!(
                "config.context/unsupported-argument: {other:?} has no configuration value tag"
            )))
        }
    })
}

/// Resolve the external backend directory declared in `pac.at` (`back: { project: "../x" }` or `back: "../x"`).
pub fn external_backend_dir(project_dir: &Path) -> Option<PathBuf> {
    let pac = project_dir.join("pac.at");
    if !pac.is_file() {
        return None;
    }
    let mut probe = Obj::new();
    probe.set("port", Value::Str(AutoStr::from("win32")));
    let cfg = AutoConfig::from_file(&pac, &probe).ok()?;
    let dir = match cfg.root.get_prop("back") {
        Value::Obj(obj) => obj
            .get("project")
            .map(|v| v.to_astr().trim().to_string())
            .filter(|s| !s.is_empty())?,
        v => {
            let s = v.to_astr().trim().to_string();
            if s.is_empty() {
                return None;
            }
            s
        }
    };
    let p = project_dir.join(dir);
    Some(p.canonicalize().unwrap_or(p))
}

/// Locate the contract file (`src/back/api.at` -> `back/api.at` -> external backend `<project>/api.at`).
pub fn resolve_back_api(project_dir: &Path) -> Option<PathBuf> {
    if let Some(p) = resolve_local_back_api(project_dir) {
        return Some(p);
    }
    let api = external_backend_dir(project_dir)?.join("api.at");
    api.is_file().then_some(api)
}

/// Collect `#[api]` annotated function names from the project's `api.at` contract.
pub fn api_contract_fn_names(project_dir: &Path) -> Vec<String> {
    let Some(api_path) = resolve_back_api(project_dir) else {
        return Vec::new();
    };
    let Ok(code) = std::fs::read_to_string(&api_path) else {
        return Vec::new();
    };
    let mut names = Vec::new();
    let mut pending_api = false;
    for line in code.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with("//") {
            continue;
        }
        if trimmed.starts_with("#[api") {
            pending_api = true;
            continue;
        }
        if pending_api {
            if let Some(rest) = trimmed.strip_prefix("fn ") {
                let name: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                if !name.is_empty() {
                    names.push(name);
                }
            }
            pending_api = false;
        }
    }
    names
}

/// Front-end `.at` path variant of [`api_contract_fn_names`].
pub fn api_contract_fn_names_for_front(front_at: &Path) -> Vec<String> {
    let mut ancestor = front_at.parent();
    for _ in 0..3 {
        let Some(dir) = ancestor else { break };
        if dir.join("src").join("back").join("api.at").is_file()
            || dir.join("back").join("api.at").is_file()
        {
            return api_contract_fn_names(dir);
        }
        ancestor = dir.parent();
    }
    Vec::new()
}

/// Evaluate an Auto configuration / data snippet into an `auto_atom::Atom`
/// through the ACE configuration document engine (zero legacy AST/Parser).
pub fn parse_atom(code: &str) -> auto_atom::AtomResult<auto_atom::Atom> {
    if code.trim().is_empty() {
        return Ok(auto_atom::Atom::Empty);
    }
    // Compatibility bridge: AutoConfig's ACE document lane uses `var` for
    // local bindings while legacy `.at` data snippets (e.g. `lets.at`) may use `let`.
    // Also expose top-level variable bindings so `Atom` consumers see bound values.
    let mut rewritten = String::with_capacity(code.len() + 64);
    let mut var_exports: Vec<String> = Vec::new();
    for line in code.lines() {
        let trimmed = line.trim_start();
        let indent = &line[..line.len() - trimmed.len()];
        if let Some(rest) = trimmed.strip_prefix("let ") {
            rewritten.push_str(indent);
            rewritten.push_str("var ");
            rewritten.push_str(rest);
            rewritten.push('\n');
            if let Some((lhs, _)) = rest.split_once('=') {
                let name = lhs.split_whitespace().next().unwrap_or("");
                if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    var_exports.push(name.to_string());
                }
            }
        } else {
            rewritten.push_str(line);
            rewritten.push('\n');
        }
    }
    for name in &var_exports {
        rewritten.push_str(&format!("{name}: {name}\n"));
    }

    // Normalize newline-separated elements inside `[...]` arrays (legacy Atom data allows
    // `{ ... }\n { ... }` without commas).
    let rewritten = insert_array_commas(&rewritten);

    let cfg = AutoConfig::from_code(rewritten, &Obj::new())
        .map_err(|e| auto_atom::AtomError::ConversionFailed(e.to_string()))?;
    if cfg.root.props_iter().next().is_none() && cfg.root.kids_len() == 0 {
        return Ok(auto_atom::Atom::Empty);
    }
    Ok(auto_atom::Atom::Node(cfg.root))
}

fn insert_array_commas(src: &str) -> String {
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut out = String::with_capacity(len + 16);
    let mut bracket_stack: Vec<char> = Vec::new();
    let mut in_str = false;
    let mut i = 0usize;
    let mut last_sig: Option<u8> = None;

    while i < len {
        let b = bytes[i];
        if in_str {
            out.push(b as char);
            if b == b'\\' && i + 1 < len {
                out.push(bytes[i + 1] as char);
                i += 2;
                continue;
            }
            if b == b'"' {
                in_str = false;
                last_sig = Some(b'"');
            }
            i += 1;
            continue;
        }
        if b == b'/' && i + 1 < len && bytes[i + 1] == b'/' {
            while i < len && bytes[i] != b'\n' {
                out.push(bytes[i] as char);
                i += 1;
            }
            continue;
        }
        if b == b'"' {
            in_str = true;
            out.push('"');
            i += 1;
            continue;
        }
        if b == b'\n' && bracket_stack.last() == Some(&'[') {
            if let Some(prev) = last_sig {
                if prev != b'[' && prev != b',' {
                    let mut j = i + 1;
                    while j < len && matches!(bytes[j], b' ' | b'\t' | b'\r' | b'\n') {
                        j += 1;
                    }
                    if j < len && bytes[j] != b']' && bytes[j] != b',' {
                        out.push(',');
                        last_sig = Some(b',');
                    }
                }
            }
            out.push('\n');
            i += 1;
            continue;
        }
        match b {
            b'[' | b'{' | b'(' => bracket_stack.push(b as char),
            b']' | b'}' | b')' => {
                bracket_stack.pop();
            }
            _ => {}
        }
        if !b.is_ascii_whitespace() {
            last_sig = Some(b);
        }
        let ch = src[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_atom_handles_pairs_lets_and_empty() {
        assert!(matches!(parse_atom("   ").unwrap(), auto_atom::Atom::Empty));
        let pair_atom = parse_atom("name: \"x\"\nversion: 2\n").unwrap();
        let auto_atom::Atom::Node(node) = pair_atom else {
            panic!("expected Atom::Node");
        };
        assert_eq!(node.get_prop("name").to_astr(), "x");
        assert_eq!(node.get_prop("version").to_astr(), "2");

        let let_atom = parse_atom("let x = 42\nlet y = \"hello\"\n").unwrap();
        let auto_atom::Atom::Node(let_node) = let_atom else {
            panic!("expected Atom::Node");
        };
        assert_eq!(let_node.get_prop("x").to_astr(), "42");
        assert_eq!(let_node.get_prop("y").to_astr(), "hello");

        let products = parse_atom("products: [\n    { name: \"A\", price: 10 }\n    { name: \"B\", price: 20 }\n]\n").unwrap();
        let auto_atom::Atom::Node(p_node) = products else {
            panic!("expected Atom::Node for products");
        };
        assert!(!p_node.get_prop("products").is_nil());
    }
}
