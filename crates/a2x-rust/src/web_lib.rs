//! Web / backend Rust library emission powered directly by the ACE frontend
//! (`ace_core::source::packages::parse_web_package_source`).
//!
//! Replaces the legacy `auto-generation-core::rust_backend` transpiler for Web
//! `src/back/*.at` companion modules and inline `#[api]` handler bodies (PLAN-1320 Wave 4).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use ace_foreign_contract::manual::AdmittedForeign;
use ace_foreign_contract::resource::{ResKind, ResOut, ResourceForm};

use ace_core::source::ast::{
    AggArmBody, Arg, BinOp, Block, ClosureBody, Expr, ExprKind, FnItem, Item, MatchPattern,
    Param, ParamMode, PlaceOp, PlaceStep, Receiver, Stmt, TypeAnn, TypeRef, TypeWord,
};
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{parse_web_package_source, PackageImport, PackageSyntax};

/// Options controlling Rust library / handler body emission.
#[derive(Debug, Clone, Default)]
pub struct WebLibOptions {
    pub module_name: String,
    pub source_dir: Option<PathBuf>,
    pub async_ctx: bool,
    pub known_types: Vec<(String, Vec<(String, String)>)>,
    pub known_params: Vec<(String, String)>,
    pub rust_provider: Option<Arc<AdmittedForeign>>,
}

/// Core stdlib reference recorded during Web emission for downstream
/// `auto_stdlib_assembly` proof generation.
#[derive(Debug, Clone)]
pub struct WebStdlibRef {
    pub module: String,
    pub symbol: String,
    pub emitted: String,
    pub is_import: bool,
}

/// Full emitted Rust module source plus collected stdlib references.
#[derive(Debug, Clone)]
pub struct WebLibOutput {
    pub rust_code: String,
    pub stdlib_refs: Vec<WebStdlibRef>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum RType {
    I64,
    I32,
    U32,
    U64,
    I8,
    U8,
    F32,
    F64,
    Bool,
    Char,
    StrView,
    StringOwned,
    JsonValue,
    SqliteDb,
    List(Box<RType>),
    Option(Box<RType>),
    Result(Box<RType>),
    Tuple(Vec<RType>),
    User(String),
    Unit,
    Unknown,
}

impl RType {
    fn is_copy(&self) -> bool {
        matches!(
            self,
            RType::I64
                | RType::I32
                | RType::U32
                | RType::U64
                | RType::I8
                | RType::U8
                | RType::F32
                | RType::F64
                | RType::Bool
                | RType::Char
                | RType::StrView
                | RType::Unit
        )
    }

    fn is_string_like(&self) -> bool {
        matches!(self, RType::StrView | RType::StringOwned)
    }

    fn to_rust_storage(&self) -> String {
        match self {
            RType::I64 => "i64".to_string(),
            RType::I32 => "i32".to_string(),
            RType::U32 => "u32".to_string(),
            RType::U64 => "u64".to_string(),
            RType::I8 => "i8".to_string(),
            RType::U8 => "u8".to_string(),
            RType::F32 => "f32".to_string(),
            RType::F64 => "f64".to_string(),
            RType::Bool => "bool".to_string(),
            RType::Char => "char".to_string(),
            RType::StrView | RType::StringOwned => "String".to_string(),
            RType::JsonValue => "serde_json::Value".to_string(),
            RType::SqliteDb => "a2r_std::sqlite::SqliteDb".to_string(),
            RType::List(inner) => format!("Vec<{}>", inner.to_rust_storage()),
            RType::Option(inner) => format!("Option<{}>", inner.to_rust_storage()),
            RType::Result(inner) => format!("Result<{}, String>", inner.to_rust_storage()),
            RType::Tuple(elems) => {
                let parts: Vec<String> = elems.iter().map(|e| e.to_rust_storage()).collect();
                format!("({})", parts.join(", "))
            }
            RType::User(name) => name.clone(),
            RType::Unit => "()".to_string(),
            RType::Unknown => "serde_json::Value".to_string(),
        }
    }

    fn to_rust_param(&self) -> String {
        match self {
            RType::StrView => "&str".to_string(),
            other => other.to_rust_storage(),
        }
    }

    fn from_type_word(w: TypeWord, for_param: bool) -> Self {
        match w {
            TypeWord::Int => RType::I64,
            TypeWord::I32 => RType::I32,
            TypeWord::Bool => RType::Bool,
            TypeWord::Str => {
                if for_param {
                    RType::StrView
                } else {
                    RType::StringOwned
                }
            }
            TypeWord::StrOwned => RType::StringOwned,
            TypeWord::Char => RType::Char,
            TypeWord::Void => RType::Unit,
            TypeWord::I8 => RType::I8,
            TypeWord::U8 | TypeWord::Byte => RType::U8,
            TypeWord::Uint | TypeWord::U32 => RType::U32,
            TypeWord::I64 => RType::I64,
            TypeWord::U64 => RType::U64,
            TypeWord::Float => RType::F64,
            TypeWord::Double | TypeWord::F64 => RType::F64,
        }
    }

    fn from_type_ann(ann: &TypeAnn, for_param: bool) -> Self {
        Self::from_type_ref(&ann.kind, for_param)
    }

    fn from_type_ref(tr: &TypeRef, for_param: bool) -> Self {
        match tr {
            TypeRef::Builtin(w) => Self::from_type_word(*w, for_param),
            TypeRef::Inferred => RType::Unknown,
            TypeRef::TyVar(id) => match id.name.as_str() {
                "List" | "list" => RType::List(Box::new(RType::JsonValue)),
                _ => RType::User(id.name.clone()),
            },
            TypeRef::Record(id) => match id.name.as_str() {
                "JsonValue" => RType::JsonValue,
                "SqliteDb" => RType::SqliteDb,
                "any" => RType::JsonValue,
                // Auto's bare `List` (no type arg) is the dynamic JSON list.
                // It is a type name token, not a record; recognizing it as
                // List<JsonValue> makes `nodes[i].field` emit bracket access
                // and gives list locals their real element type.
                "List" | "list" => RType::List(Box::new(RType::JsonValue)),
                "str" => {
                    if for_param {
                        RType::StrView
                    } else {
                        RType::StringOwned
                    }
                }
                "Str" => RType::StringOwned,
                "int" => RType::I64,
                "float" => RType::F64,
                "bool" => RType::Bool,
                other => RType::User(other.to_string()),
            },
            TypeRef::Optional(inner) => {
                RType::Option(Box::new(Self::from_type_ann(inner, false)))
            }
            TypeRef::Generic { name, args } => match name.name.as_str() {
                "List" | "Vec" | "Array" => {
                    let elem = args
                        .first()
                        .map(|a| Self::from_type_ann(a, false))
                        .unwrap_or(RType::JsonValue);
                    RType::List(Box::new(elem))
                }
                "Option" | "May" => {
                    let elem = args
                        .first()
                        .map(|a| Self::from_type_ann(a, false))
                        .unwrap_or(RType::JsonValue);
                    RType::Option(Box::new(elem))
                }
                "Future" => args
                    .first()
                    .map(|a| Self::from_type_ann(a, false))
                    .unwrap_or(RType::Unit),
                other => RType::User(other.to_string()),
            },
            TypeRef::Tuple(items) => {
                RType::Tuple(items.iter().map(|i| Self::from_type_ann(i, false)).collect())
            }
            TypeRef::Function { .. } => RType::Unknown,
            TypeRef::ResultBang(inner) => {
                RType::Result(Box::new(Self::from_type_ann(inner, false)))
            }
            TypeRef::Stream(inner) => Self::from_type_ann(inner, false),
            // PLAN-1348: a fixed-length array is the `List<T>` value type.
            TypeRef::FixedArr { elem, .. } => Self::from_type_ann(elem, false),
        }
    }

    fn from_str_spec(raw: &str, for_param: bool) -> Self {
        let s = raw.trim();
        if let Some(inner) = s.strip_prefix('?') {
            return RType::Option(Box::new(Self::from_str_spec(inner, false)));
        }
        if let Some(inner) = s.strip_suffix('?') {
            return RType::Option(Box::new(Self::from_str_spec(inner, false)));
        }
        if let Some(inner) = s.strip_prefix("[]") {
            return RType::List(Box::new(Self::from_str_spec(inner, false)));
        }
        if let Some(rest) = s.strip_prefix("List<").and_then(|v| v.strip_suffix('>')) {
            return RType::List(Box::new(Self::from_str_spec(rest, false)));
        }
        if let Some(rest) = s.strip_prefix("Future<").and_then(|v| v.strip_suffix('>')) {
            return Self::from_str_spec(rest, false);
        }
        match s {
            "int" | "i64" => RType::I64,
            "i32" => RType::I32,
            "uint" | "u32" => RType::U32,
            "u64" => RType::U64,
            "i8" => RType::I8,
            "u8" | "byte" => RType::U8,
            "float" | "double" | "f64" => RType::F64,
            "f32" => RType::F32,
            "bool" => RType::Bool,
            "char" => RType::Char,
            "str" => {
                if for_param {
                    RType::StrView
                } else {
                    RType::StringOwned
                }
            }
            "Str" => RType::StringOwned,
            "void" | "()" | "" => RType::Unit,
            "JsonValue" | "any" => RType::JsonValue,
            "SqliteDb" => RType::SqliteDb,
            other => RType::User(other.to_string()),
        }
    }
}

#[derive(Debug, Clone)]
struct FnSig {
    params: Vec<RType>,
    mut_args: Vec<bool>,
    ret: RType,
    is_async: bool,
}

impl FnSig {
    fn from_function(f: &FnItem) -> Self {
        Self {
            params: f.params.iter().map(|p| RType::from_type_ann(&p.ty, true)).collect(),
            mut_args: f.params.iter().map(|p| p.mode == ParamMode::Mut).collect(),
            ret: RType::from_type_ann(&f.ret, false),
            is_async: declared_async_body(f).is_some(),
        }
    }
}

#[derive(Debug, Clone)]
struct GlobalInfo {
    rust_ident: String,
    ty: RType,
}

const CORE_STDLIB_MODULES: &[&str] = &[
    "io", "sys", "fs", "json", "http", "time", "env", "process", "path", "math", "str", "list",
    "hashmap", "sqlite", "rand", "hash", "zip",
];

const BUILTIN_CALLABLES: &[&str] = &[
    "Some",
    "None",
    "Ok",
    "Err",
    "print",
    "println",
    "format",
    "type_of",
    "len",
    "str",
    "int",
    "i64",
    "i32",
    "float",
    "f64",
    "bool",
    "char",
    "min",
    "max",
    "abs",
    "range",
    "json_condition",
    "bearer_token",
    "uuid",
    "cstr",
];

const STDLIB_MODULES: &[&str] = &[
    "Env", "env", "Hash", "Time", "fs", "sqlite", "time", "rand", "json", "http", "hash", "zip",
    "io", "math", "process", "sys", "path", "str",
];

/// Read Rust provider declarations through the same parser used for emission.
pub fn web_rust_imports(source: &str) -> Vec<String> {
    let normalized = normalize_back_source(source);
    let Ok(syntax) = parse_web_package_source(&normalized, FrontBudget::WORK_OWNED_64MIB) else {
        return Vec::new();
    };
    syntax.program.items.iter().filter_map(|item| match item {
        Item::UseRs(import) if import.lang == "rs" => Some(import.provider.name.clone()),
        _ => None,
    }).collect()
}

fn web_foreign_return(decl: &ace_foreign_contract::manual::SourceDecl) -> Option<RType> {
    let resource = decl.resource()?;
    if decl.is_event() || resource.async_completion || resource.params != [ResKind::ViewText] {
        return None;
    }
    match resource.form {
        ResourceForm::Pure { ret: ResOut::I32 } => Some(RType::I64),
        ResourceForm::Pure { ret: ResOut::Bool } => Some(RType::Bool),
        _ => None,
    }
}

/// Project the shared A2R ABI wrappers onto Web's borrowed text and int/bool types.
pub fn emit_web_provider_bridge(provider: &AdmittedForeign) -> Result<String, String> {
    let mut source = r#"
type A2xResult<T> = Result<T, std::convert::Infallible>;
static CALL: std::sync::Mutex<()> = std::sync::Mutex::new(());
extern "C" { fn f0_panic_flag() -> *mut u32; }

fn call<T>(f: impl FnOnce() -> T) -> T {
    let guard = CALL.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    // The generated shim exposes its process-local atomic panic flag.
    let flag = unsafe { std::sync::atomic::AtomicU32::from_ptr(f0_panic_flag()) };
    let value = f();
    let panicked = flag.swap(0, std::sync::atomic::Ordering::Relaxed) != 0;
    drop(guard);
    assert!(!panicked, "checked Rust provider panicked");
    value
}
"#.to_string();
    for declaration in provider.source_declarations_ref() {
        let Some(ret) = web_foreign_return(declaration) else { continue };
        source.push_str(&crate::foreign_bridge::wrapper_source_with_link(declaration, None)
            .map_err(|error| format!("{}: {error}", declaration.name))?);
        let name = &declaration.name;
        let (rust_ret, conversion) = match ret {
            RType::I64 => ("i64", ".into()"),
            RType::Bool => ("bool", ""),
            _ => unreachable!(),
        };
        source.push_str(&format!(
            "\npub fn {}(text: &str) -> {rust_ret} {{\n    call(|| a2x_foreign_{name}(text).unwrap()){conversion}\n}}\n",
            escape_rust_ident(name),
        ));
    }
    Ok(source)
}

/// Emit a complete Web / backend `.at` module as idiomatic Rust library code.
pub fn emit_web_module(source: &str, opts: &WebLibOptions) -> Result<WebLibOutput, String> {
    let normalized = normalize_back_source(source);
    let syntax = parse_web_package_source(&normalized, FrontBudget::WORK_OWNED_64MIB)
        .map_err(|diags| format_parse_errors(&opts.module_name, &normalized, &diags))?;

    let mut emitter = WebEmitter::new(opts);
    emitter.seed_companion_modules(&syntax);
    emitter.register_module_items(&syntax);
    emitter.register_rust_provider(&syntax, opts.rust_provider.as_deref())?;
    let rust_code = emitter.emit_module(&syntax)?;
    Ok(WebLibOutput {
        rust_code,
        stdlib_refs: emitter.stdlib_refs,
    })
}

pub struct WebApiOutput {
    pub module: WebLibOutput,
    /// Rust calls using the variables bound by the HTTP transport.
    pub calls: std::collections::BTreeMap<String, String>,
}

#[derive(Debug)]
pub enum WebApiError {
    Parse(String),
    Emit(String),
}

/// Compile the authored functions together whenever the endpoint needs its
/// module namespace. Transports own extraction and reply mapping.
pub fn emit_scoped_web_api(
    source: &str,
    opts: &WebLibOptions,
    endpoints: &std::collections::BTreeSet<&str>,
) -> Result<Option<WebApiOutput>, WebApiError> {
    let normalized = normalize_back_source(source);
    let syntax = parse_web_package_source(&normalized, FrontBudget::WORK_OWNED_64MIB)
        .map_err(|diags| WebApiError::Parse(format_parse_errors(&opts.module_name, &normalized, &diags)))?;
    let needs_scope = syntax.program.items.iter().any(|item| matches!(item, Item::UseRs(import) if import.lang == "rs"))
        || syntax.imports.iter().any(|imp| {
        imp.path.len() > 1 && !matches!(imp.path[0].as_str(), "auto" | "std")
    })
        || syntax.program.items.iter().any(|item| match item {
            Item::Fn(f) => !endpoints.contains(f.name.name.as_str()),
            Item::Store(_) | Item::Const(_) => true,
            _ => false,
        });
    if !needs_scope {
        return Ok(None);
    }
    let mut emitter = WebEmitter::new(opts);
    emitter.seed_companion_modules(&syntax);
    emitter.register_module_items(&syntax);
    emitter.register_rust_provider(&syntax, opts.rust_provider.as_deref()).map_err(WebApiError::Emit)?;
    let mut calls = std::collections::BTreeMap::new();
    for item in &syntax.program.items {
        let Item::Fn(f) = item else { continue };
        let name = f.name.name.as_str();
        if !endpoints.contains(name) || f.proto {
            continue;
        }
        if !syntax.exports.contains(name) {
            return Err(WebApiError::Emit(format!("{}: endpoint `{name}` is not exported", opts.module_name)));
        }
        let args = f
            .params
            .iter()
            .map(|p| {
                let name = escape_rust_ident(&p.name.name);
                match (RType::from_type_ann(&p.ty, true), &p.mode) {
                    (RType::StrView, ParamMode::Mut) => format!("&mut {name}"),
                    (RType::StrView, _) => format!("&{name}"),
                    (_, ParamMode::Mut) => format!("&mut {name}"),
                    _ => name,
                }
            })
            .collect::<Vec<_>>()
            .join(", ");
        let await_suffix = if declared_async_body(&f).is_some() { ".await" } else { "" };
        calls.insert(name.to_string(), format!("crate::__auto_api_scope::{name}({args}){await_suffix}"));
    }
    let rust_code = emitter.emit_module(&syntax).map_err(WebApiError::Emit)?;
    Ok(Some(WebApiOutput {
        module: WebLibOutput { rust_code, stdlib_refs: emitter.stdlib_refs },
        calls,
    }))
}

/// Emit indented Rust lines for an inline `#[api]` handler body using `opts.known_types`
/// and `opts.known_params`.
pub fn emit_handler_body(
    body_source: &str,
    opts: &WebLibOptions,
) -> Result<(Vec<String>, Vec<WebStdlibRef>), String> {
    emit_handler_body_with_return(body_source, opts, None)
}

pub fn emit_handler_body_with_return(
    body_source: &str,
    opts: &WebLibOptions,
    return_type: Option<&str>,
) -> Result<(Vec<String>, Vec<WebStdlibRef>), String> {
    let mut synthetic = String::new();
    for (name, fields) in &opts.known_types {
        synthetic.push_str("type ");
        synthetic.push_str(name);
        synthetic.push_str(" {\n");
        for (fname, fty) in fields {
            synthetic.push_str(&format!("    {} {}\n", fname, normalize_type_token(fty)));
        }
        synthetic.push_str("}\n");
    }
    let sig_params: Vec<String> = opts
        .known_params
        .iter()
        .map(|(n, ty)| format!("{} {}", n, normalize_type_token(ty)))
        .collect();
    let norm_body = normalize_back_source(body_source);
    synthetic.push_str(&format!(
        "fn __handler({}) {{\n{}\n}}\n",
        sig_params.join(", "),
        norm_body
    ));

    let syntax = parse_web_package_source(&synthetic, FrontBudget::WORK_OWNED_64MIB)
        .map_err(|diags| format_parse_errors(&opts.module_name, &synthetic, &diags))?;

    let mut emitter = WebEmitter::new(opts);
    emitter.register_module_items(&syntax);
    let handler = syntax
        .program
        .items
        .iter()
        .find_map(|item| match item {
            Item::Fn(f) if f.name.name == "__handler" => Some(f),
            _ => None,
        })
        .ok_or_else(|| "failed to extract synthetic handler body".to_string())?;

    let ret_ty = return_type
        .map(|ty| RType::from_str_spec(ty, false))
        .unwrap_or(RType::Unknown);
    let mut ctx = FnCtx::new(&handler.params, ret_ty);
    ctx.async_ctx = opts.async_ctx;
    for (name, ty) in &opts.known_params {
        ctx.locals
            .insert(name.clone(), RType::from_str_spec(ty, false));
    }
    let count = body_stmt_count(&handler.body);
    let mut lines = Vec::new();
    for (idx, stmt) in handler.body.stmts.iter().enumerate() {
        let is_tail_expr = idx + 1 == count && ctx.is_expr_tail;
        let mut st_lines = emitter.emit_stmt(stmt, &mut ctx, is_tail_expr)?;
        lines.append(&mut st_lines);
    }
    Ok((lines, emitter.stdlib_refs))
}

fn format_parse_errors(module_name: &str, source: &str, diags: &[ace_core::atom_text::Diagnostic]) -> String {
    let msgs: Vec<String> = diags
        .iter()
        .map(|d| {
            let before = source.get(..d.span.start).unwrap_or_default();
            let line = before.bytes().filter(|byte| *byte == b'\n').count() + 1;
            let column = before.rsplit('\n').next().unwrap_or_default().chars().count() + 1;
            format!("{module_name}.at: {} (normalized source {line}:{column})", d.message)
        })
        .collect();
    if msgs.is_empty() {
        format!("{}.at: parse error", module_name)
    } else {
        msgs.join("; ")
    }
}

fn normalize_type_token(raw: &str) -> String {
    let s = raw.trim();
    if let Some(rest) = s.strip_prefix("[]") {
        return format!("List<{}>", normalize_type_token(rest));
    }
    s.to_string()
}

/// Normalize historic Auto back-module surface idioms (`pub type Foo = { a: str, b: int }`,
/// `[]Type`, bare empty list literal `= []`, standalone `#[api(...)]`) so ACE's
/// `parse_packages_front_auto` parses all existing fixtures cleanly.
fn normalize_back_source(src: &str) -> String {
    let normalized = src.replace("\r\n", "\n");
    let no_attrs = strip_api_attr_lines(&normalized);
    let types_fixed = rewrite_record_alias_types(&no_attrs);
    let slices_fixed = rewrite_legacy_literals_and_slices(&types_fixed);
    rewrite_empty_typed_list_inits(&slices_fixed)
}

fn strip_api_attr_lines(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    for line in src.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if trimmed.starts_with("#[api(") {
            out.push('\n');
        } else {
            out.push_str(line);
        }
    }
    out
}

fn rewrite_record_alias_types(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    for line in src.split_inclusive('\n') {
        let trimmed = line.trim_start();
        let is_pub = trimmed.starts_with("pub type ");
        let is_plain = trimmed.starts_with("type ");
        if (is_pub || is_plain) && trimmed.contains("= {") && trimmed.trim_end().ends_with('}') {
            let indent = &line[..line.len() - trimmed.len()];
            let prefix = if is_pub { "pub type " } else { "type " };
            let after_kw = &trimmed[prefix.len()..];
            if let Some((lhs, rhs)) = after_kw.split_once('=') {
                let type_name = lhs.trim();
                let rhs = rhs.trim();
                if let Some(body) = rhs.strip_prefix('{').and_then(|s| s.strip_suffix('}')) {
                    out.push_str(&format!("{indent}{prefix}{type_name} {{\n"));
                    for field in split_top_level_commas(body) {
                        let f = field.trim();
                        if f.is_empty() {
                            continue;
                        }
                        if let Some((fname, fty)) = f.split_once(':') {
                            out.push_str(&format!(
                                "{indent}    {} {}\n",
                                fname.trim(),
                                normalize_type_token(fty.trim())
                            ));
                        } else {
                            out.push_str(&format!("{indent}    {}\n", f));
                        }
                    }
                    out.push_str(&format!("{indent}}}\n"));
                    continue;
                }
            }
        }
        out.push_str(line);
    }
    out
}

fn split_top_level_commas(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut depth = 0i32;
    let mut last = 0usize;
    let mut in_str = false;
    let bytes = s.as_bytes();
    let mut i = 0;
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
        } else {
            match b {
                b'"' => in_str = true,
                b'<' | b'(' | b'[' | b'{' => depth += 1,
                b'>' | b')' | b']' | b'}' => depth = (depth - 1).max(0),
                b',' if depth == 0 => {
                    out.push(&s[last..i]);
                    last = i + 1;
                }
                _ => {}
            }
        }
        i += 1;
    }
    out.push(&s[last..]);
    out
}

fn rewrite_legacy_literals_and_slices(src: &str) -> String {
    let mut out = String::with_capacity(src.len() + 32);
    let mut i = 0usize;
    let bytes = src.as_bytes();
    let mut in_str = false;
    let mut in_line_comment = false;
    while i < bytes.len() {
        let b = bytes[i];
        if in_line_comment {
            out.push(src[i..].chars().next().unwrap());
            i += src[i..].chars().next().unwrap().len_utf8();
            if b == b'\n' {
                in_line_comment = false;
            }
            continue;
        }
        if in_str {
            if matches!(b, b'\n' | b'\r') {
                out.push_str(if b == b'\n' { "\\n" } else { "\\r" });
                i += 1;
                continue;
            }
            let ch = src[i..].chars().next().unwrap();
            out.push(ch);
            if b == b'\\' && i + 1 < bytes.len() {
                i += 1;
                let next = src[i..].chars().next().unwrap();
                out.push(next);
                i += next.len_utf8();
            } else {
                if b == b'"' {
                    in_str = false;
                }
                i += ch.len_utf8();
            }
            continue;
        }
        if b == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            in_line_comment = true;
            out.push_str("//");
            i += 2;
            continue;
        }
        if b == b'"' {
            in_str = true;
            out.push('"');
            i += 1;
            continue;
        }
        if b == b'[' && i + 1 < bytes.len() && bytes[i + 1] == b']' {
            let prev = if i > 0 { bytes[i - 1] } else { b' ' };
            let after = &src[i + 2..];
            let next_byte = after.as_bytes().first().copied().unwrap_or(b' ');
            let looks_like_type_start = next_byte.is_ascii_alphabetic() || next_byte == b'_';
            let preceded_by_ident = prev.is_ascii_alphanumeric() || prev == b'_';
            if !preceded_by_ident && looks_like_type_start {
                let mut end = 0usize;
                for (off, c) in after.char_indices() {
                    if c.is_ascii_alphanumeric() || c == '_' {
                        end = off + c.len_utf8();
                    } else {
                        break;
                    }
                }
                if end > 0 {
                    out.push_str("List<");
                    out.push_str(&after[..end]);
                    out.push('>');
                    i += 2 + end;
                    continue;
                }
            }
        }
        let ch = src[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn rewrite_empty_typed_list_inits(src: &str) -> String {
    let mut out = String::with_capacity(src.len());
    for line in src.split_inclusive('\n') {
        let trimmed = line.trim_start();
        if (trimmed.starts_with("var ") || trimmed.starts_with("let "))
            && trimmed.contains("List<")
            && trimmed.trim_end().ends_with("= []")
        {
            if let Some(lt) = line.find("List<") {
                let mut depth = 0i32;
                let mut end_gt = None;
                for (off, ch) in line[lt + 4..].char_indices() {
                    match ch {
                        '<' => depth += 1,
                        '>' => {
                            depth -= 1;
                            if depth == 0 {
                                end_gt = Some(lt + 4 + off + 1);
                                break;
                            }
                        }
                        _ => {}
                    }
                }
                if let Some(end) = end_gt {
                    let list_ty = &line[lt..end];
                    if let Some(pos) = line.rfind("= []") {
                        out.push_str(&line[..pos]);
                        out.push_str(&format!("= {list_ty}.new()"));
                        out.push_str(&line[pos + 4..]);
                        continue;
                    }
                }
            }
        }
        out.push_str(line);
    }
    out
}

fn body_stmt_count(b: &Block) -> usize {
    b.stmts.len()
}

struct WebEmitter {
    module_name: String,
    source_dir: Option<PathBuf>,
    async_ctx: bool,
    types: BTreeMap<String, Vec<(String, RType)>>,
    enums: BTreeSet<String>,
    fn_sigs: HashMap<String, FnSig>,
    rust_provider_calls: BTreeMap<String, bool>,
    companion_fn_sigs: HashMap<String, HashMap<String, FnSig>>,
    globals: HashMap<String, GlobalInfo>,
    imported_modules: BTreeMap<String, Vec<String>>,
    bare_crate_uses: BTreeSet<String>,
    imported_items: BTreeSet<String>,
    stdlib_imports: Vec<(String, String)>,
    stdlib_refs: Vec<WebStdlibRef>,
    recorded_refs: HashSet<(String, String, String, bool)>,
}

impl WebEmitter {
    fn new(opts: &WebLibOptions) -> Self {
        let mut types = BTreeMap::new();
        for (name, fields) in &opts.known_types {
            let mapped = fields
                .iter()
                .map(|(fnm, fty)| (fnm.clone(), RType::from_str_spec(fty, false)))
                .collect();
            types.insert(name.clone(), mapped);
        }
        Self {
            module_name: opts.module_name.clone(),
            source_dir: opts.source_dir.clone(),
            async_ctx: opts.async_ctx,
            types,
            enums: BTreeSet::new(),
            fn_sigs: HashMap::new(),
            rust_provider_calls: BTreeMap::new(),
            companion_fn_sigs: HashMap::new(),
            globals: HashMap::new(),
            imported_modules: BTreeMap::new(),
            bare_crate_uses: BTreeSet::new(),
            imported_items: BTreeSet::new(),
            stdlib_imports: Vec::new(),
            stdlib_refs: Vec::new(),
            recorded_refs: HashSet::new(),
        }
    }

    fn register_rust_provider(
        &mut self,
        syntax: &PackageSyntax,
        provider: Option<&AdmittedForeign>,
    ) -> Result<(), String> {
        let mut imported = false;
        for item in &syntax.program.items {
            let Item::UseRs(import) = item else { continue };
            if import.lang != "rs" {
                continue;
            }
            let name = &import.provider.name;
            let Some(provider) = provider.filter(|p| p.manifest().provider == *name) else {
                return Err(format!("{}.at: web.foreign.provider: {name} is not admitted", self.module_name));
            };
            if imported {
                return Err(format!("{}.at: web.foreign.duplicate: {name}", self.module_name));
            }
            imported = true;
            for declaration in provider.source_declarations_ref() {
                let name = &declaration.name;
                if self.fn_sigs.contains_key(name) || self.imported_items.contains(name)
                    || self.types.contains_key(name) || self.enums.contains(name)
                    || self.globals.contains_key(name) || BUILTIN_CALLABLES.contains(&name.as_str())
                {
                    return Err(format!("{}.at: web.foreign.conflict: {name}", self.module_name));
                }
                let ret = web_foreign_return(declaration);
                self.rust_provider_calls.insert(name.clone(), ret.is_some());
                if let Some(ret) = ret {
                    self.fn_sigs.insert(name.clone(), FnSig {
                        params: vec![RType::StrView],
                        mut_args: vec![false],
                        ret,
                        is_async: false,
                    });
                }
            }
        }
        Ok(())
    }

    fn record_stdlib_call(&mut self, module: &str, symbol: &str, emitted: String) {
        if !CORE_STDLIB_MODULES.contains(&module) {
            return;
        }
        let key = (
            module.to_string(),
            symbol.to_string(),
            emitted.clone(),
            false,
        );
        if self.recorded_refs.insert(key) {
            self.stdlib_refs.push(WebStdlibRef {
                module: module.to_string(),
                symbol: symbol.to_string(),
                emitted,
                is_import: false,
            });
        }
    }

    fn record_stdlib_import(&mut self, module: &str, symbol: &str) {
        if !CORE_STDLIB_MODULES.contains(&module) {
            return;
        }
        // Types like JsonValue are not symbol imports in assembly contracts.
        if symbol.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
            return;
        }
        let key = (module.to_string(), symbol.to_string(), String::new(), true);
        if self.recorded_refs.insert(key) {
            self.stdlib_refs.push(WebStdlibRef {
                module: module.to_string(),
                symbol: symbol.to_string(),
                emitted: String::new(),
                is_import: true,
            });
        }
    }

    fn seed_companion_modules(&mut self, syntax: &PackageSyntax) {
        let mut comp_mods: BTreeSet<String> = BTreeSet::new();
        for imp in &syntax.imports {
            self.classify_import(imp, &mut comp_mods);
        }
        let Some(dir) = self.source_dir.clone() else {
            return;
        };
        for m in comp_mods {
            let path = dir.join(format!("{m}.at"));
            let Ok(text) = std::fs::read_to_string(&path) else {
                continue;
            };
            let norm = normalize_back_source(&text);
            let Ok(comp_syntax) = parse_web_package_source(&norm, FrontBudget::WORK_OWNED_64MIB) else {
                continue;
            };
            for item in &comp_syntax.program.items {
                match item {
                    Item::Fn(f) => {
                        let mut sig = FnSig::from_function(f);
                        sig.ret = self.function_return_type(f);
                        self.companion_fn_sigs
                            .entry(m.clone())
                            .or_default()
                            .insert(f.name.name.clone(), sig.clone());
                        if self.imported_modules.get(&m)
                            .is_some_and(|names| names.contains(&f.name.name))
                        {
                            self.fn_sigs.insert(f.name.name.clone(), sig);
                        } else {
                            self.fn_sigs.entry(f.name.name.clone()).or_insert(sig);
                        }
                    }
                    Item::Type(t) => {
                        let fields = t
                            .fields
                            .iter()
                            .map(|fl| (fl.name.name.clone(), RType::from_type_ann(&fl.ty, false)))
                            .collect();
                        self.types.entry(t.name.name.clone()).or_insert(fields);
                    }
                    Item::Enum(e) => {
                        self.enums.insert(e.name.name.clone());
                    }
                    _ => {}
                }
            }
        }
    }

    fn classify_import(&mut self, imp: &PackageImport, comp_mods: &mut BTreeSet<String>) {
        if imp.path.is_empty() {
            return;
        }
        let first = imp.path[0].as_str();
        if first == "auto" || first == "std" {
            if imp.path.len() >= 3 {
                let m = imp.path[1].as_str();
                let sym = imp.path.last().unwrap().as_str();
                let bound = imp.bound_name().to_string();
                // Named imports from a native companion follow the same
                // crate-relative path as a bare "use auto.<module>".
                if first == "auto" && imp.path.len() == 3 && !CORE_STDLIB_MODULES.contains(&m) {
                    let item = if bound == sym {
                        sym.to_owned()
                    } else {
                        format!("{sym} as {bound}")
                    };
                    self.imported_items.insert(bound);
                    self.imported_modules.entry(m.to_owned()).or_default().push(item);
                    return;
                }
                self.imported_items.insert(bound);
                self.stdlib_imports.push((m.to_string(), sym.to_string()));
                self.record_stdlib_import(m, sym);
            } else if imp.path.len() == 2 {
                let m = imp.path[1].as_str();
                self.imported_items.insert(m.to_string());
                if CORE_STDLIB_MODULES.contains(&m) {
                    self.stdlib_imports.push((m.to_string(), m.to_string()));
                } else {
                    self.bare_crate_uses.insert(m.to_string());
                }
            }
            return;
        }
        if imp.path.len() == 1 {
            let m = imp.path[0].clone();
            comp_mods.insert(m.clone());
            self.imported_items.insert(m);
            return;
        }
        if imp.path.len() == 2 {
            let m = imp.path[0].clone();
            let sym = imp.path[1].clone();
            comp_mods.insert(m.clone());
            self.imported_items.insert(imp.bound_name().to_string());
            self.imported_modules.entry(m).or_default().push(sym);
        } else {
            let m = imp.path[..imp.path.len() - 1].join("::");
            let sym = imp.path.last().unwrap().clone();
            self.imported_items.insert(imp.bound_name().to_string());
            self.imported_modules.entry(m).or_default().push(sym);
        }
    }

    fn register_module_items(&mut self, syntax: &PackageSyntax) {
        for item in &syntax.program.items {
            match item {
                Item::Type(t) => {
                    let fields: Vec<(String, RType)> = t
                        .fields
                        .iter()
                        .map(|fl| (fl.name.name.clone(), RType::from_type_ann(&fl.ty, false)))
                        .collect();
                    self.types.insert(t.name.name.clone(), fields);
                    for m in &t.methods {
                        let key = format!("{}.{}", t.name.name, m.name.name);
                        self.fn_sigs.insert(key, FnSig::from_function(m));
                    }
                }
                Item::Enum(e) => {
                    self.enums.insert(e.name.name.clone());
                }
                Item::Fn(f) if !f.proto => {
                    let mut sig = FnSig::from_function(f);
                    sig.ret = self.function_return_type(f);
                    self.fn_sigs
                        .insert(f.name.name.clone(), sig);
                }
                Item::Store(s) => {
                    let rust_ident = global_rust_ident(&s.name.name);
                    let ty = self.infer_store_type(&s.ty, &s.value);
                    self.globals.insert(
                        s.name.name.clone(),
                        GlobalInfo { rust_ident, ty },
                    );
                }
                Item::Const(c) => {
                    let rust_ident = global_rust_ident(&c.name.name);
                    let ty = self.infer_store_type(&c.ty, &c.value);
                    self.globals.insert(
                        c.name.name.clone(),
                        GlobalInfo { rust_ident, ty },
                    );
                }
                _ => {}
            }
        }
    }

    fn infer_store_type(&self, ann: &TypeAnn, init: &Expr) -> RType {
        let ty = RType::from_type_ann(ann, false);
        if ty != RType::Unknown {
            return ty;
        }
        self.guess_expr_type(init, &HashMap::new())
    }

    fn http_resource_rust_type(&self, ty: &RType) -> Option<String> {
        let RType::User(name) = ty else { return None };
        let resource = if let Some(qualified) = name.strip_prefix("http.") {
            qualified
        } else {
            let imported_from_http = self.stdlib_imports.iter().any(|(module, symbol)| {
                module == "http" && symbol == name
            });
            if self.types.contains_key(name) || self.enums.contains(name)
                || (self.imported_items.contains(name) && !imported_from_http)
            {
                return None;
            }
            name
        };
        matches!(resource, "FileResponse" | "UploadRequest" | "UploadSession" | "UploadReceipt")
            .then(|| format!("a2r_std::http::{resource}"))
    }

    fn emit_module(&mut self, syntax: &PackageSyntax) -> Result<String, String> {
        let mut out = String::new();
        out.push_str("#![allow(unused_variables, unused_mut, unused_parens, unused_imports, dead_code, non_snake_case, non_camel_case_types)]\n\n");

        let has_type = |name: &str| {
            let resource = RType::User(name.to_owned());
            !self.types.contains_key(name)
                && !self.enums.contains(name)
                && !self.imported_items.contains(name)
                && syntax.program.items.iter().any(|item| match item {
                    Item::Fn(f) => RType::from_type_ann(&f.ret, false) == resource
                        || f.params.iter().any(|p| RType::from_type_ann(&p.ty, true) == resource),
                    _ => false,
                })
        };
        let resources = ["FileResponse", "UploadRequest", "UploadReceipt", "UploadSession"]
            .into_iter().filter(|name| has_type(name)).collect::<Vec<_>>();
        if !resources.is_empty() {
            out.push_str(&format!("use a2r_std::http::{{{}}};\n\n", resources.join(", ")));
        }

        for bare in &self.bare_crate_uses {
            out.push_str(&format!("use crate::{};\n", bare));
        }
        if !self.bare_crate_uses.is_empty() && self.imported_modules.is_empty() {
            out.push('\n');
        }
        for (mod_name, items) in &self.imported_modules {
            if items.is_empty() {
                continue;
            }
            if items.len() == 1 {
                out.push_str(&format!("use crate::{}::{};\n", mod_name, items[0]));
            } else {
                out.push_str(&format!(
                    "use crate::{}::{{{}}};\n",
                    mod_name,
                    items.join(", ")
                ));
            }
        }
        if !self.imported_modules.is_empty() {
            out.push('\n');
        }

        // Globals & Consts
        let mut emitted_global = false;
        for item in &syntax.program.items {
            match item {
                Item::Store(s) => {
                    let info = self.globals.get(&s.name.name).unwrap().clone();
                    let mut ctx = FnCtx::empty();
                    let init_str = self.emit_expr(&s.value, &mut ctx, Some(&info.ty))?;
                    let ty_str = info.ty.to_rust_storage();
                    out.push_str(&format!(
                        "static {}: once_cell::sync::Lazy<std::sync::Mutex<{}>> = once_cell::sync::Lazy::new(|| std::sync::Mutex::new({}));\n",
                        info.rust_ident, ty_str, init_str
                    ));
                    emitted_global = true;
                }
                Item::Const(c) => {
                    let info = self.globals.get(&c.name.name).unwrap().clone();
                    let mut ctx = FnCtx::empty();
                    let init_str = self.emit_expr(&c.value, &mut ctx, Some(&info.ty))?;
                    let ty_str = info.ty.to_rust_storage();
                    out.push_str(&format!(
                        "static {}: once_cell::sync::Lazy<std::sync::Mutex<{}>> = once_cell::sync::Lazy::new(|| std::sync::Mutex::new({}));\n",
                        info.rust_ident, ty_str, init_str
                    ));
                    emitted_global = true;
                }
                _ => {}
            }
        }
        if emitted_global {
            out.push('\n');
        }

        // Types & Enums
        for item in &syntax.program.items {
            match item {
                Item::Type(t) => {
                    out.push_str(&self.emit_type_item(t, syntax)?);
                    out.push('\n');
                }
                Item::Enum(e) => {
                    let vis = if syntax.exports.contains(&e.name.name) {
                        "pub "
                    } else {
                        ""
                    };
                    out.push_str("#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]\n");
                    out.push_str(&format!("{}enum {} {{\n", vis, e.name.name));
                    for arm in &e.arms {
                        if let Some(p) = &arm.payload {
                            let pt = RType::from_type_ann(p, false).to_rust_storage();
                            out.push_str(&format!("    {}({}),\n", arm.name.name, pt));
                        } else if !arm.fields.is_empty() {
                            let fs: Vec<String> = arm
                                .fields
                                .iter()
                                .map(|(n, ty)| {
                                    format!(
                                        "{}: {}",
                                        n.name,
                                        RType::from_type_ann(ty, false).to_rust_storage()
                                    )
                                })
                                .collect();
                            out.push_str(&format!("    {} {{ {} }},\n", arm.name.name, fs.join(", ")));
                        } else {
                            out.push_str(&format!("    {},\n", arm.name.name));
                        }
                    }
                    out.push_str("}\n\n");
                }
                _ => {}
            }
        }

        // Functions
        for item in &syntax.program.items {
            if let Item::Fn(f) = item {
                if f.proto {
                    continue;
                }
                let is_pub = syntax.exports.contains(&f.name.name);
                out.push_str(&self.emit_fn_item(f, is_pub, None)?);
                out.push('\n');
            }
        }

        Ok(out)
    }

    fn emit_type_item(&mut self, t: &ace_core::source::ast::TypeItem, syntax: &PackageSyntax) -> Result<String, String> {
        let mut out = String::new();
        let vis = if syntax.exports.contains(&t.name.name) {
            "pub "
        } else {
            ""
        };
        out.push_str("#[derive(Debug, Clone, Default, PartialEq, serde::Serialize, serde::Deserialize)]\n");
        out.push_str(&format!("{}struct {} {{\n", vis, t.name.name));
        for f in &t.fields {
            let fty = RType::from_type_ann(&f.ty, false).to_rust_storage();
            out.push_str(&format!("    pub {}: {},\n", escape_rust_ident(&f.name.name), fty));
        }
        out.push_str("}\n");

        if !t.methods.is_empty() {
            out.push_str(&format!("\nimpl {} {{\n", t.name.name));
            for m in &t.methods {
                if !m.proto {
                    out.push_str(&self.emit_fn_item(m, true, Some(&t.name.name))?);
                }
            }
            out.push_str("}\n");
        }
        Ok(out)
    }

    fn emit_fn_item(
        &mut self,
        f: &FnItem,
        is_pub: bool,
        owner: Option<&str>,
    ) -> Result<String, String> {
        let mut out = String::new();
        let vis = if is_pub { "pub " } else { "" };
        let async_body = declared_async_body(f);
        let body = async_body.unwrap_or(&f.body);
        let async_ctx = async_body.is_some() || (self.async_ctx && owner.is_none());
        let async_kw = if async_ctx { "async " } else { "" };
        let ret_ty = self.function_return_type(f);
        let mut ctx = FnCtx::new(&f.params, ret_ty.clone());
        ctx.async_ctx = async_ctx;
        ctx.analyze_block(body, &self.globals);
        let mut param_strs = Vec::new();
        if owner.is_some() {
            match f.receiver {
                Receiver::View => param_strs.push("&self".to_string()),
                Receiver::Mut => param_strs.push("&mut self".to_string()),
                Receiver::Static | Receiver::Free => {}
            }
        }
        for p in &f.params {
            let pty = RType::from_type_ann(&p.ty, true);
            let mut_kw = match p.mode {
                ParamMode::Mut if pty != RType::StrView => "&mut ",
                _ => "",
            };
            let ty_text = if pty == RType::StrView && p.mode == ParamMode::Mut {
                "&mut String".to_string()
            } else {
                let ty = self.http_resource_rust_type(&pty).unwrap_or_else(|| pty.to_rust_param());
                format!("{mut_kw}{ty}")
            };
            let binding = if p.mode != ParamMode::Mut && ctx.mutated_vars.contains(&p.name.name) {
                "mut "
            } else {
                ""
            };
            param_strs.push(format!("{binding}{}: {}", escape_rust_ident(&p.name.name), ty_text));
        }

        let ret_str = if ret_ty == RType::Unit {
            String::new()
        } else {
            let ty = self.http_resource_rust_type(&ret_ty).unwrap_or_else(|| ret_ty.to_rust_storage());
            format!(" -> {ty}")
        };

        let indent = if owner.is_some() { "    " } else { "" };
        out.push_str(&format!(
            "{}{}{}fn {}({}) {} {{\n",
            indent,
            vis,
            async_kw,
            f.name.name,
            param_strs.join(", "),
            ret_str
        ));

        let stmts_len = body.stmts.len();
        for (idx, stmt) in body.stmts.iter().enumerate() {
            let is_tail = idx + 1 == stmts_len && ret_ty != RType::Unit;
            let lines = self.emit_stmt(stmt, &mut ctx, is_tail)?;
            for l in lines {
                out.push_str(indent);
                out.push_str("    ");
                out.push_str(&l);
                out.push('\n');
            }
        }
        out.push_str(&format!("{}}}\n", indent));
        Ok(out)
    }

    fn function_return_type(&self, function: &FnItem) -> RType {
        if function.ret.kind != TypeRef::Inferred {
            return RType::from_type_ann(&function.ret, false);
        }
        if block_has_matching_return(&function.body, |expr| !is_bare_return(expr)) {
            return RType::Unknown;
        }
        if block_has_matching_return(&function.body, is_bare_return) {
            return RType::Unit;
        }
        let Some(Stmt::ExprStmt { value, .. }) = function.body.stmts.last() else {
            return RType::Unit;
        };
        let mut locals: HashMap<String, RType> = function.params.iter()
            .map(|param| (param.name.name.clone(), RType::from_type_ann(&param.ty, true)))
            .collect();
        for stmt in &function.body.stmts {
            if let Stmt::Let { name, ann, value, .. } = stmt {
                let ty = ann.as_ref()
                    .map(|annotation| RType::from_type_ann(annotation, false))
                    .unwrap_or_else(|| self.guess_expr_type(value, &locals));
                locals.insert(name.name.clone(), ty);
            }
        }
        self.guess_expr_type(value, &locals)
    }

    fn visible_global(&self, name: &str, ctx: &FnCtx) -> Option<&GlobalInfo> {
        self.globals.get(name).filter(|_| !ctx.locals.contains_key(name))
    }

    // Locals expire with their Rust block. Keep the shared read counts
    // and mutation analysis, but restore enclosing bindings between arms.
    fn emit_scoped_stmts(
        &mut self,
        block: &Block,
        ctx: &mut FnCtx,
        indent: &str,
        lines: &mut Vec<String>,
    ) -> Result<(), String> {
        let outer = ctx.locals.clone();
        for stmt in &block.stmts {
            for line in self.emit_stmt(stmt, ctx, false)? {
                lines.push(format!("{indent}{line}"));
            }
        }
        ctx.locals = outer;
        Ok(())
    }

    fn emit_stmt(
        &mut self,
        stmt: &Stmt,
        ctx: &mut FnCtx,
        is_tail_return_expr: bool,
    ) -> Result<Vec<String>, String> {
        match stmt {
            Stmt::ExprStmt { value, .. } => {
                if is_tail_return_expr && ctx.ret_ty != RType::Unit {
                    let e = self.emit_expr_owned(value, ctx, Some(&ctx.ret_ty.clone()))?;
                    return Ok(vec![self.format_return(&e, ctx)]);
                }
                let e = self.emit_expr(value, ctx, None)?;
                Ok(vec![format!("{};", e)])
            }
            Stmt::Let {
                name,
                ann,
                mutable,
                value,
                ..
            } => {
                let mut decl_ty = ann
                    .as_ref()
                    .map(|a| RType::from_type_ann(a, false))
                    .unwrap_or(RType::Unknown);
                if decl_ty == RType::Unknown {
                    let guessed = self.guess_expr_type(value, &ctx.locals);
                    if guessed != RType::Unknown {
                        decl_ty = guessed;
                    }
                } else if matches!(
                    ann.as_ref().map(|a| &a.kind),
                    Some(TypeRef::Record(id) | TypeRef::TyVar(id))
                        if matches!(id.name.as_str(), "List" | "list")
                ) {
                    // A bare list may take its element type from a typed
                    // initializer. In particular File.read_bytes returns
                    // Vec<i64>, which File.write_bytes accepts by reference.
                    if let typed @ RType::List(_) = self.guess_expr_type(value, &ctx.locals) {
                        decl_ty = typed;
                    }
                }
                let val_str = self.emit_expr_owned(
                    value,
                    ctx,
                    if decl_ty != RType::Unknown {
                        Some(&decl_ty)
                    } else {
                        None
                    },
                )?;
                let mut_kw = if *mutable || ctx.mutated_vars.contains(&name.name) {
                    "mut "
                } else {
                    ""
                };
                ctx.locals.insert(name.name.clone(), decl_ty.clone());
                let ann_str = match &decl_ty {
                    RType::Unknown => String::new(),
                    other => {
                        let ty = self.http_resource_rust_type(other).unwrap_or_else(|| other.to_rust_storage());
                        format!(": {ty}")
                    }
                };
                Ok(vec![format!(
                    "let {}{}{ann_str} = {};",
                    mut_kw,
                    escape_rust_ident(&name.name),
                    val_str
                )])
            }
            Stmt::VarUninit { name, ann, .. } => {
                let decl_ty = RType::from_type_ann(ann, false);
                ctx.locals.insert(name.name.clone(), decl_ty.clone());
                Ok(vec![format!(
                    "let mut {}: {} = Default::default();",
                    escape_rust_ident(&name.name),
                    decl_ty.to_rust_storage()
                )])
            }
            Stmt::Assign { target, value, .. } => {
                let target_ty = self.resolve_assign_target_type(&target.base.name, &target.path, ctx);
                let val_str = self.emit_expr_owned(value, ctx, target_ty.as_ref())?;
                if target.path.is_empty() {
                    if let Some(g) = self.visible_global(&target.base.name, ctx) {
                        // A literal self-increment needs one shared lock. A
                        // guard used by the RHS would live through assignment.
                        if let ExprKind::Binary { op: BinOp::Add, lhs, rhs } = &value.kind {
                            if let (ExprKind::Var(source), ExprKind::IntLit(increment)) =
                                (&lhs.kind, &rhs.kind)
                            {
                                if source.name == target.base.name
                                    && matches!(
                                        g.ty,
                                        RType::I64 | RType::I32 | RType::U32 | RType::U64 | RType::I8 | RType::U8
                                    )
                                {
                                    return Ok(vec![format!(
                                        "*{}.lock().unwrap() += {};",
                                        g.rust_ident, increment
                                    )]);
                                }
                            }
                        }
                        return Ok(vec![format!("*{}.lock().unwrap() = {};", g.rust_ident, val_str)]);
                    }
                    Ok(vec![format!("{} = {};", escape_rust_ident(&target.base.name), val_str)])
                } else {
                    let fields: Vec<&str> = target.path.iter().map(|i| i.name.as_str()).collect();
                    if let Some(g) = self.visible_global(&target.base.name, ctx) {
                        return Ok(vec![format!(
                            "{}.lock().unwrap().{} = {};",
                            g.rust_ident,
                            fields.join("."),
                            val_str
                        )]);
                    }
                    Ok(vec![format!(
                        "{}.{} = {};",
                        escape_rust_ident(&target.base.name),
                        fields.join("."),
                        val_str
                    )])
                }
            }
            Stmt::IndexAssign(ia) => {
                let idx_str = self.emit_expr(&ia.index, ctx, None)?;
                let val_str = self.emit_expr_owned(&ia.value, ctx, None)?;
                if let Some(g) = self.visible_global(&ia.base.name, ctx) {
                    return Ok(vec![format!(
                        "{}.lock().unwrap()[({}) as usize] = {};",
                        g.rust_ident, idx_str, val_str
                    )]);
                }
                Ok(vec![format!(
                    "{}[({}) as usize] = {};",
                    escape_rust_ident(&ia.base.name),
                    idx_str,
                    val_str
                )])
            }
            Stmt::PlaceAssign(pa) => {
                let op_str = match pa.op {
                    PlaceOp::Set => "=",
                    PlaceOp::Add => "+=",
                    PlaceOp::Sub => "-=",
                    PlaceOp::Mul => "*=",
                    PlaceOp::Div => "/=",
                };
                let mut lhs = if let Some(g) = self.visible_global(&pa.base.name, ctx) {
                    format!("{}.lock().unwrap()", g.rust_ident)
                } else {
                    escape_rust_ident(&pa.base.name)
                };
                for step in &pa.steps {
                    match step {
                        PlaceStep::Field(f) => lhs.push_str(&format!(".{}", f.name)),
                        PlaceStep::Index(idx) => {
                            let idx_s = self.emit_expr(idx, ctx, None)?;
                            lhs.push_str(&format!("[({}) as usize]", idx_s));
                        }
                    }
                }
                let val_s = if pa.op == PlaceOp::Set {
                    self.emit_expr_owned(&pa.value, ctx, None)?
                } else {
                    self.emit_expr(&pa.value, ctx, None)?
                };
                Ok(vec![format!("{} {} {};", lhs, op_str, val_s)])
            }
            Stmt::LetDestruct { names, value, .. } => {
                let lhs: Vec<String> = names.iter().map(|n| escape_rust_ident(&n.name)).collect();
                let val_s = self.emit_expr_owned(value, ctx, None)?;
                Ok(vec![format!("let ({}) = {};", lhs.join(", "), val_s)])
            }
            Stmt::Return { value, .. } => {
                if is_bare_return(value) || ctx.ret_ty == RType::Unit {
                    if ctx.try_depth > 0 {
                        return Ok(vec!["return Some(());".to_string()]);
                    }
                    return Ok(vec!["return;".to_string()]);
                }
                let expected = if ctx.ret_ty != RType::Unknown {
                    Some(ctx.ret_ty.clone())
                } else {
                    None
                };
                let expr_s = self.emit_expr_owned(value, ctx, expected.as_ref())?;
                Ok(vec![self.format_return(&expr_s, ctx)])
            }
            Stmt::If { cond, then, els, .. } => {
                let cond_s = self.emit_cond_expr(cond, ctx)?;
                let mut lines = vec![format!("if {} {{", cond_s)];
                self.emit_scoped_stmts(then, ctx, "    ", &mut lines)?;
                if let Some(els_blk) = els {
                    lines.push("} else {".to_string());
                    self.emit_scoped_stmts(els_blk, ctx, "    ", &mut lines)?;
                }
                lines.push("}".to_string());
                Ok(lines)
            }
            Stmt::While { cond, body, .. } => {
                ctx.loop_depth += 1;
                let cond_s = self.emit_cond_expr(cond, ctx)?;
                let mut lines = vec![format!("while {} {{", cond_s)];
                self.emit_scoped_stmts(body, ctx, "    ", &mut lines)?;
                lines.push("}".to_string());
                ctx.loop_depth -= 1;
                Ok(lines)
            }
            Stmt::Loop { body, .. } => {
                ctx.loop_depth += 1;
                let mut lines = vec!["loop {".to_string()];
                self.emit_scoped_stmts(body, ctx, "    ", &mut lines)?;
                lines.push("}".to_string());
                ctx.loop_depth -= 1;
                Ok(lines)
            }
            Stmt::Break { .. } => Ok(vec!["break;".to_string()]),
            Stmt::Continue { .. } => Ok(vec!["continue;".to_string()]),
            Stmt::ForIn {
                var,
                value,
                iter,
                body,
                ..
            } => {
                ctx.loop_depth += 1;
                let iter_ty = self.guess_expr_type(iter, &ctx.locals);
                let iter_s = if let ExprKind::Range {
                    start,
                    end,
                    inclusive,
                } = &iter.kind
                {
                    let a = self.emit_expr(start, ctx, None)?;
                    let b = self.emit_expr(end, ctx, None)?;
                    if *inclusive {
                        format!("({}..={})", a, b)
                    } else {
                        format!("({}..{})", a, b)
                    }
                } else if iter_ty == RType::JsonValue {
                    let source = self.emit_expr(iter, ctx, None)?;
                    format!("({source}).as_array().cloned().unwrap_or_default()")
                } else if iter_ty.is_string_like() && value.is_none() {
                    let source = self.emit_expr(iter, ctx, None)?;
                    format!("({source}).chars()")
                } else {
                    self.emit_expr_owned(iter, ctx, None)?
                };
                let elem_ty = match iter_ty {
                    RType::List(inner) => *inner,
                    RType::JsonValue => RType::JsonValue,
                    ty if ty.is_string_like() => RType::Char,
                    _ => RType::Unknown,
                };
                let outer = ctx.locals.clone();
                let pat = if let Some(val) = value {
                    ctx.locals.insert(var.name.clone(), RType::Unknown);
                    ctx.locals.insert(val.name.clone(), RType::Unknown);
                    format!("({}, {})", escape_rust_ident(&var.name), escape_rust_ident(&val.name))
                } else {
                    ctx.locals.insert(var.name.clone(), elem_ty);
                    escape_rust_ident(&var.name)
                };
                let mut lines = vec![format!("for {} in {} {{", pat, iter_s)];
                self.emit_scoped_stmts(body, ctx, "    ", &mut lines)?;
                lines.push("}".to_string());
                ctx.locals = outer;
                ctx.loop_depth -= 1;
                Ok(lines)
            }
            Stmt::Try {
                body,
                catch,
                finally,
                ..
            } => {
                let mut lines = Vec::new();
                if let Some(catch) = catch.as_ref().filter(|_| !ctx.async_ctx && finally.is_none()) {
                    let inner = ctx.ret_ty.to_rust_storage();
                    lines.push(format!(
                        "match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<{inner}> {{"
                    ));
                    ctx.try_depth += 1;
                    self.emit_scoped_stmts(body, ctx, "    ", &mut lines)?;
                    ctx.try_depth -= 1;
                    lines.push("    None".to_string());
                    lines.push("})) {".to_string());
                    let on_return = self.format_return("__v", ctx);
                    lines.push(format!("    Ok(Some(__v)) => {{ {on_return} }}"));
                    if is_tail_return_expr && ctx.ret_ty != RType::Unit {
                        lines.push("    Ok(None) => unreachable!(\"Auto try completed without a return value\"),".to_string());
                    } else {
                        lines.push("    Ok(None) => {}".to_string());
                    }
                    lines.push("    Err(_) => {".to_string());
                    if let Some(bind) = &catch.bind {
                        lines.push(format!("        let {} = String::new();", escape_rust_ident(&bind.name)));
                    }
                    self.emit_scoped_stmts(&catch.body, ctx, "        ", &mut lines)?;
                    lines.push("    }".to_string());
                    lines.push("}".to_string());
                    return Ok(lines);
                }
                if block_has_return(body) {
                    let inner_ret = if ctx.ret_ty == RType::Unit {
                        "()".to_string()
                    } else {
                        ctx.ret_ty.to_rust_storage()
                    };
                    ctx.try_depth += 1;
                    let mut try_lines = Vec::new();
                    self.emit_scoped_stmts(body, ctx, "", &mut try_lines)?;
                    ctx.try_depth -= 1;
                    let outer_ret = if ctx.try_depth > 0 {
                        "return Some(__v);"
                    } else {
                        "return __v;"
                    };
                    lines.push(format!(
                        "if let Some(__v) = (|| -> Option<{}> {{",
                        inner_ret
                    ));
                    for l in try_lines {
                        lines.push(format!("    {}", l));
                    }
                    lines.push("    None".to_string());
                    lines.push(format!("}})() {{ {} }}", outer_ret));
                } else {
                    for s in &body.stmts {
                        lines.extend(self.emit_stmt(s, ctx, false)?);
                    }
                }
                if let Some(c) = catch {
                    for s in &c.body.stmts {
                        lines.extend(self.emit_stmt(s, ctx, false)?);
                    }
                }
                if let Some(f) = finally {
                    for s in &f.stmts {
                        lines.extend(self.emit_stmt(s, ctx, false)?);
                    }
                }
                Ok(lines)
            }
            Stmt::Hold {
                name, bind, body, ..
            } => {
                let b_ty = ctx
                    .locals
                    .get(&name.name)
                    .cloned()
                    .unwrap_or(RType::Unknown);
                let outer = ctx.locals.clone();
                ctx.locals.insert(bind.name.clone(), b_ty);
                let mut lines = vec!["{".to_string()];
                lines.push(format!(
                    "    let {} = {}.clone();",
                    escape_rust_ident(&bind.name),
                    escape_rust_ident(&name.name)
                ));
                self.emit_scoped_stmts(body, ctx, "    ", &mut lines)?;
                lines.push("}".to_string());
                ctx.locals = outer;
                Ok(lines)
            }
            Stmt::IsMatch {
                scrutinee, arms, ..
            } => {
                let mut lines = vec![format!("match {} {{", escape_rust_ident(&scrutinee.name))];
                for arm in arms {
                    let p = match &arm.qual {
                        Some(q) => format!("{}::{}", q.name, arm.pattern.name),
                        None => arm.pattern.name.clone(),
                    };
                    let pat = match &arm.binding {
                        Some(b) => format!("{}({})", p, escape_rust_ident(&b.name)),
                        None => p,
                    };
                    lines.push(format!("    {} => {{", pat));
                    self.emit_scoped_stmts(&arm.body, ctx, "        ", &mut lines)?;
                    lines.push("    }".to_string());
                }
                lines.push("}".to_string());
                Ok(lines)
            }
            Stmt::AggIsMatch {
                scrutinee, arms, ..
            } => {
                let s_str = self.emit_expr(scrutinee, ctx, None)?;
                let mut lines = vec![format!("match {} {{", s_str)];
                for arm in arms {
                    let pat = match &arm.pat {
                        MatchPattern::Variant {
                            qual,
                            name,
                            bindings,
                        } => {
                            let head = match qual {
                                Some(q) => format!("{}::{}", q.name, name.name),
                                None => name.name.clone(),
                            };
                            if bindings.is_empty() {
                                head
                            } else {
                                let bs: Vec<String> = bindings
                                    .iter()
                                    .map(|b| escape_rust_ident(&b.name))
                                    .collect();
                                format!("{}({})", head, bs.join(", "))
                            }
                        }
                        MatchPattern::IntLit(v) => v.to_string(),
                        MatchPattern::BoolLit(v) => v.to_string(),
                        MatchPattern::StrLit(s) => format!("{:?}", s),
                        MatchPattern::Else => "_".to_string(),
                    };
                    let guard_str = if let Some(g) = &arm.guard {
                        format!(" if {}", self.emit_cond_expr(g, ctx)?)
                    } else {
                        String::new()
                    };
                    lines.push(format!("    {}{} => {{", pat, guard_str));
                    match &arm.body {
                        AggArmBody::Block(b) => {
                            self.emit_scoped_stmts(b, ctx, "        ", &mut lines)?;
                        }
                        AggArmBody::Expr(e) => {
                            let es = self.emit_expr(e, ctx, None)?;
                            lines.push(format!("        {};", es));
                        }
                    }
                    lines.push("    }".to_string());
                }
                lines.push("}".to_string());
                Ok(lines)
            }
            Stmt::Yield { value, .. } => {
                let es = self.emit_expr_owned(value, ctx, None)?;
                Ok(vec![format!("yield {};", es)])
            }
            Stmt::With {
                expr, bind, body, ..
            } => {
                let es = self.emit_expr(expr, ctx, None)?;
                let mut lines = vec!["{".to_string()];
                if let Some(b) = bind {
                    lines.push(format!("    let mut {} = {};", escape_rust_ident(&b.name), es));
                } else {
                    lines.push(format!("    let _guard = {};", es));
                }
                self.emit_scoped_stmts(body, ctx, "    ", &mut lines)?;
                lines.push("}".to_string());
                Ok(lines)
            }
            Stmt::NestedFn { item } => {
                let code = self.emit_fn_item(item, false, None)?;
                Ok(code.lines().map(|l| l.to_string()).collect())
            }
            Stmt::HashIf { then, .. } => {
                let mut lines = Vec::new();
                for s in &then.stmts {
                    lines.extend(self.emit_stmt(s, ctx, false)?);
                }
                Ok(lines)
            }
            Stmt::HashFor { .. } | Stmt::HashIs { .. } => Ok(Vec::new()),
        }
    }

    fn format_return(&self, expr_s: &str, ctx: &FnCtx) -> String {
        if ctx.try_depth > 0 {
            format!("return Some({});", expr_s)
        } else {
            format!("return {};", expr_s)
        }
    }

    fn emit_cond_expr(&mut self, expr: &Expr, ctx: &mut FnCtx) -> Result<String, String> {
        let ty = self.guess_expr_type(expr, &ctx.locals);
        if ty == RType::JsonValue || ty == RType::Unknown && self.looks_dynamic_json(expr, ctx) {
            let e = self.emit_expr(expr, ctx, None)?;
            return Ok(format!("a2r_std::json_condition(&({}))", e));
        }
        self.emit_expr(expr, ctx, Some(&RType::Bool))
    }

    fn looks_dynamic_json(&self, expr: &Expr, ctx: &FnCtx) -> bool {
        match &expr.kind {
            ExprKind::Field { base, .. } => {
                self.guess_expr_type(base, &ctx.locals) == RType::JsonValue
                    || self.looks_dynamic_json(base, ctx)
            }
            ExprKind::Index { base, .. } => {
                self.guess_expr_type(base, &ctx.locals) == RType::JsonValue
                    || self.looks_dynamic_json(base, ctx)
            }
            ExprKind::Var(id) => ctx.locals.get(&id.name) == Some(&RType::JsonValue),
            _ => false,
        }
    }

    fn emit_expr_owned(
        &mut self,
        expr: &Expr,
        ctx: &mut FnCtx,
        expected: Option<&RType>,
    ) -> Result<String, String> {
        let s = self.emit_expr(expr, ctx, expected)?;
        let ty = self.guess_expr_type(expr, &ctx.locals);
        if let Some(RType::List(inner)) = expected {
            if **inner == RType::JsonValue && ty == RType::JsonValue {
                // `var kids List = nd.children`: dynamic Auto lists are
                // Vec<Value>, so project an array-valued JSON field/list.
                return Ok(format!("({s}).as_array().cloned().unwrap_or_default()"));
            }
        }
        if expected == Some(&RType::JsonValue)
            && ty != RType::JsonValue
            && ty != RType::Unknown
        {
            // Dynamic lists (`List` = Vec<serde_json::Value>) must accept
            // ints, strings and nested arrays without forcing a typed Vec.
            if matches!(&expr.kind, ExprKind::ArrayLit(elems) if elems.is_empty()) {
                return Ok("serde_json::json!([])".to_string());
            }
            return Ok(format!("serde_json::json!({s})"));
        }
        if ty == RType::Char && expected == Some(&RType::I64) {
            return Ok(format!("(({s}) as i64)"));
        }
        if ty == RType::JsonValue {
            let conversion = match expected {
                Some(RType::I64) => Some("as_int"),
                Some(RType::F64) => Some("as_number"),
                Some(RType::Bool) => Some("as_bool"),
                Some(RType::StringOwned) => Some("as_string"),
                _ => None,
            };
            if let Some(conversion) = conversion {
                return Ok(format!("a2r_std::json::{conversion}(&({s}))"));
            }
        }
        match &expr.kind {
            ExprKind::StrLit(_) => {
                if expected != Some(&RType::StrView) {
                    return Ok(format!("{}.to_string()", s));
                }
                return Ok(s);
            }
            ExprKind::Var(id) => {
                if let Some(g) = self.visible_global(&id.name, ctx) {
                    // A guard temporary in a call can live through the whole
                    // statement, including another call using the same global.
                    return Ok(format!("{{ let value = {}.lock().unwrap().clone(); value }}", g.rust_ident));
                }
                if ty == RType::StrView && expected != Some(&RType::StrView) {
                    return Ok(format!("{}.to_string()", s));
                }
                if !ty.is_copy() && expected != Some(&RType::StrView) {
                    let rem = ctx.remaining_uses(&id.name);
                    if ctx.loop_depth > 0 || rem > 0 {
                        return Ok(format!("{}.clone()", s));
                    }
                }
            }
            ExprKind::Index { .. } => {
                if !ty.is_copy() && expected != Some(&RType::StrView) {
                    return Ok(format!("{}.clone()", s));
                }
            }
            ExprKind::Field { base, .. } => {
                if !ty.is_copy()
                    && expected != Some(&RType::StrView)
                    && (self.guess_expr_type(base, &ctx.locals) == RType::JsonValue
                        || matches!(expected, Some(RType::StringOwned | RType::User(_))))
                {
                    if self.guess_expr_type(base, &ctx.locals) == RType::JsonValue {
                        return Ok(format!("{}.clone()", s));
                    }
                }
                if !ty.is_copy()
                    && expected != Some(&RType::StrView)
                    && matches!(base.kind, ExprKind::Var(_))
                    && (ty == RType::StringOwned || ty == RType::Unknown)
                    && matches!(
                        expected,
                        Some(RType::StringOwned | RType::List(_) | RType::User(_))
                    )
                {
                    return Ok(format!("{}.clone()", s));
                }
            }
            _ => {}
        }
        Ok(s)
    }

    fn emit_expr_as_arg(
        &mut self,
        expr: &Expr,
        ctx: &mut FnCtx,
        param_ty: Option<&RType>,
    ) -> Result<String, String> {
        if let ExprKind::Var(id) = &expr.kind {
            ctx.consume_use(&id.name);
        }
        let actual = self.guess_expr_type(expr, &ctx.locals);
        match param_ty {
            Some(RType::SqliteDb) if matches!(expr.kind, ExprKind::Var(_)) => {
                // Auto connections are shared handles. The Rust facade's clone
                // retains the same connection and transaction.
                let handle = self.emit_expr(expr, ctx, None)?;
                Ok(format!("({handle}).clone()"))
            }
            Some(RType::StrView) => {
                let s = self.emit_expr(expr, ctx, Some(&RType::StrView))?;
                if actual == RType::JsonValue {
                    // `ext_icon(nd.label)` / `has_id(expanded, nd.id)`:
                    // project a JSON scalar into the expected &str argument.
                    return Ok(format!("({s}).as_str().unwrap_or_default()"));
                }
                match &expr.kind {
                    ExprKind::StrLit(_) => Ok(s),
                    ExprKind::Var(id) => {
                        if self.visible_global(&id.name, ctx).is_some() {
                            return Ok(format!("&({s})"));
                        }
                        if actual == RType::StrView {
                            Ok(s)
                        } else {
                            Ok(format!("&{}", s))
                        }
                    }
                    _ => {
                        if actual == RType::StrView {
                            Ok(s)
                        } else {
                            Ok(format!("&({})", s))
                        }
                    }
                }
            }
            Some(RType::Unknown) | None => {
                if let ExprKind::Binary { op, lhs, rhs } = &expr.kind {
                    if matches!(
                        op,
                        BinOp::Eq
                            | BinOp::Ne
                            | BinOp::Lt
                            | BinOp::Le
                            | BinOp::Gt
                            | BinOp::Ge
                            | BinOp::And
                            | BinOp::Or
                    ) {
                        let l = self.emit_expr(lhs, ctx, None)?;
                        let r = self.emit_expr(rhs, ctx, None)?;
                        return Ok(format!("{} {} {}", l, op.as_str(), r));
                    }
                }
                if matches!(expr.kind, ExprKind::Var(_)) && !actual.is_copy() {
                    if let ExprKind::Var(id) = &expr.kind {
                        if self.globals.contains_key(&id.name) {
                            return self.emit_expr_owned(expr, ctx, param_ty);
                        }
                        if ctx.loop_depth > 0 || ctx.remaining_uses(&id.name) > 0 {
                            let s = self.emit_expr(expr, ctx, None)?;
                            return Ok(format!("{}.clone()", s));
                        }
                    }
                }
                self.emit_expr(expr, ctx, param_ty)
            }
            Some(other) => self.emit_expr_owned(expr, ctx, Some(other)),
        }
    }

    fn emit_expr(
        &mut self,
        expr: &Expr,
        ctx: &mut FnCtx,
        expected: Option<&RType>,
    ) -> Result<String, String> {
        match &expr.kind {
            ExprKind::IntLit(n) => Ok(n.to_string()),
            ExprKind::TypedLit { ty, bits } => match ty {
                TypeWord::Float => Ok(format!("{:?}f32", f32::from_bits(*bits as u32))),
                TypeWord::F64 | TypeWord::Double => {
                    Ok(format!("{:?}f64", f64::from_bits(*bits)))
                }
                TypeWord::I64 | TypeWord::Int => Ok(format!("{}i64", *bits as i64)),
                TypeWord::U64 => Ok(format!("{}u64", *bits)),
                TypeWord::U32 | TypeWord::Uint => Ok(format!("{}u32", *bits as u32)),
                TypeWord::I32 => Ok(format!("{}i32", *bits as i32)),
                TypeWord::I8 => Ok(format!("{}i8", *bits as i8)),
                TypeWord::U8 | TypeWord::Byte => Ok(format!("{}u8", *bits as u8)),
                _ => Ok((*bits as i64).to_string()),
            },
            ExprKind::BoolLit(b) => Ok(b.to_string()),
            ExprKind::StrLit(s) => {
                if expected == Some(&RType::StringOwned) {
                    Ok(format!("{:?}.to_string()", s))
                } else {
                    Ok(format!("{:?}", s))
                }
            }
            ExprKind::CharLit(c) => {
                let ch = char::from_u32(*c).unwrap_or('\0');
                Ok(format!("{:?}", ch))
            }
            ExprKind::NilLit if matches!(expected, Some(RType::Option(_))) => Ok("None".to_string()),
            ExprKind::NilLit => Ok("serde_json::Value::Null".to_string()),
            ExprKind::Var(id) => {
                if let Some(g) = self.visible_global(&id.name, ctx) {
                    // A guard temporary in a call can live through the whole
                    // statement, including another call using the same global.
                    return Ok(format!("{{ let value = {}.lock().unwrap().clone(); value }}", g.rust_ident));
                }
                if id.name == "None" {
                    return Ok("None".to_string());
                }
                Ok(escape_rust_ident(&id.name))
            }
            ExprKind::TextDisplay(inner) => {
                let s = self.emit_expr(inner, ctx, None)?;
                Ok(format!("format!(\"{{}}\", {})", s))
            }
            ExprKind::TupleLit(elems) => {
                let parts: Result<Vec<String>, String> = elems
                    .iter()
                    .map(|e| self.emit_expr(e, ctx, None))
                    .collect();
                Ok(format!("({})", parts?.join(", ")))
            }
            ExprKind::ArrayLit(elems) => {
                let elem_exp = match expected {
                    Some(RType::List(inner)) => Some(inner.as_ref()),
                    _ => None,
                };
                let parts: Result<Vec<String>, String> = elems
                    .iter()
                    .map(|e| self.emit_expr_owned(e, ctx, elem_exp))
                    .collect();
                Ok(format!("vec![{}]", parts?.join(", ")))
            }
            ExprKind::ObjectLit { fields } => {
                let mut pairs = Vec::new();
                for f in fields {
                    let k = match &f.key {
                        ace_core::hir::ObjectKey::Text(t) => t.clone(),
                        ace_core::hir::ObjectKey::Int(n) => n.to_string(),
                        ace_core::hir::ObjectKey::Bool(b) => b.to_string(),
                    };
                    let v = self.emit_expr(&f.value, ctx, None)?;
                    pairs.push(format!("{:?}: {}", k, v));
                }
                Ok(format!("serde_json::json!({{ {} }})", pairs.join(", ")))
            }
            ExprKind::Index { base, index } => {
                let b_str = self.emit_expr(base, ctx, None)?;
                let i_str = self.emit_expr(index, ctx, None)?;
                let b_ty = self.guess_expr_type(base, &ctx.locals);
                if b_ty == RType::JsonValue {
                    Ok(format!("{}[({}) as usize]", b_str, i_str))
                } else {
                    Ok(format!("{}[({}) as usize]", b_str, i_str))
                }
            }
            ExprKind::Unary { op, operand } => {
                let o = self.emit_expr(operand, ctx, None)?;
                Ok(format!("({}{})", op.as_str(), o))
            }
            ExprKind::Binary { op, lhs, rhs } => self.emit_binary(*op, lhs, rhs, ctx, expected),
            ExprKind::If {
                cond,
                then,
                else_chain,
                els,
                ..
            } => {
                let c0 = self.emit_cond_expr(cond, ctx)?;
                let t0 = self.emit_expr_owned(then, ctx, expected)?;
                let mut out = format!("if {} {{ {} }}", c0, t0);
                for (ec, eb) in else_chain {
                    let ecs = self.emit_cond_expr(ec, ctx)?;
                    let ebs = self.emit_expr_owned(eb, ctx, expected)?;
                    out.push_str(&format!(" else if {} {{ {} }}", ecs, ebs));
                }
                if let Some(el) = els {
                    let els_s = self.emit_expr_owned(el, ctx, expected)?;
                    out.push_str(&format!(" else {{ {} }}", els_s));
                }
                Ok(out)
            }
            ExprKind::Field { base, name } => {
                if name.name == "wait" && self.is_async_call(base, ctx) {
                    if !ctx.async_ctx {
                        return Err(format!("{}.at: waiting for a Future requires an asynchronous function", self.module_name));
                    }
                    let call = self.emit_expr(base, ctx, None)?;
                    return Ok(format!("({call}).await"));
                }
                let b_ty = self.guess_expr_type(base, &ctx.locals);
                if b_ty == RType::JsonValue || self.looks_dynamic_json(base, ctx) {
                    let b_str = self.emit_expr(base, ctx, None)?;
                    return Ok(format!("{}[{:?}]", b_str, name.name));
                }
                let b_str = self.emit_expr(base, ctx, None)?;
                Ok(format!("{}.{}", b_str, escape_rust_ident(&name.name)))
            }
            ExprKind::CtorNamed { ty, fields, .. } => {
                let type_fields = self.types.get(&ty.name).cloned();
                let mut fs = Vec::new();
                for fl in fields {
                    let f_exp = type_fields.as_ref().and_then(|list| {
                        list.iter()
                            .find(|(n, _)| n == &fl.name.name)
                            .map(|(_, t)| t.clone())
                    });
                    let v = self.emit_expr_owned(&fl.value, ctx, f_exp.as_ref())?;
                    fs.push(format!("{}: {}", escape_rust_ident(&fl.name.name), v));
                }
                Ok(format!("{} {{ {} }}", ty.name, fs.join(", ")))
            }
            ExprKind::Call { callee, args } => self.emit_call(&callee.name, args, ctx),
            ExprKind::ConstCall { callee, args, .. } => self.emit_call(&callee.name, args, ctx),
            ExprKind::CallValue { callee, args } => {
                let c_str = self.emit_expr(callee, ctx, None)?;
                let a_strs: Result<Vec<String>, String> = args
                    .iter()
                    .map(|a| self.emit_expr_as_arg(arg_expr(a), ctx, None))
                    .collect();
                Ok(format!("({})({})", c_str, a_strs?.join(", ")))
            }
            ExprKind::Method { recv, name, args }
            | ExprKind::MethodCall {
                recv, name, args, ..
            } => self.emit_method_call(recv, &name.name, args, ctx, expected),
            ExprKind::ViewArg { name } => Ok(escape_rust_ident(&name.name)),
            ExprKind::MutArg { name } => Ok(format!("&mut {}", escape_rust_ident(&name.name))),
            ExprKind::Await(inner) => {
                let s = self.emit_expr(inner, ctx, None)?;
                if ctx.async_ctx {
                    Ok(format!("({}).await", s))
                } else {
                    Ok(s)
                }
            }
            ExprKind::Go(inner) => self.emit_expr(inner, ctx, None),
            ExprKind::Propagate { inner } => {
                let s = self.emit_expr(inner, ctx, None)?;
                Ok(format!("({})?", s))
            }
            ExprKind::UnwrapOr { inner, fallback } => {
                let a = self.emit_expr(inner, ctx, None)?;
                let b = self.emit_expr_owned(fallback, ctx, None)?;
                Ok(format!("({}).unwrap_or_else(|| {})", a, b))
            }
            ExprKind::Range {
                start,
                end,
                inclusive,
            } => {
                let a = self.emit_expr(start, ctx, None)?;
                let b = self.emit_expr(end, ctx, None)?;
                if *inclusive {
                    Ok(format!("({}..={})", a, b))
                } else {
                    Ok(format!("({}..{})", a, b))
                }
            }
            ExprKind::GenericType { name, args } => {
                let ts: Vec<String> = args
                    .iter()
                    .map(|a| RType::from_type_ann(a, false).to_rust_storage())
                    .collect();
                if ts.is_empty() {
                    Ok(name.name.clone())
                } else {
                    Ok(format!("{}::<{}>", name.name, ts.join(", ")))
                }
            }
            ExprKind::Closure { params, body, .. } => {
                let ps: Vec<String> = params
                    .iter()
                    .map(|p| {
                        let ty = RType::from_type_ann(&p.ty, false);
                        if ty == RType::Unknown {
                            escape_rust_ident(&p.name.name)
                        } else {
                            format!("{}: {}", escape_rust_ident(&p.name.name), ty.to_rust_param())
                        }
                    })
                    .collect();
                let body_str = match body.as_ref() {
                    ClosureBody::Expr(e) => self.emit_expr(e, ctx, None)?,
                    ClosureBody::Block(b) => {
                        let mut lines = Vec::new();
                        for s in &b.stmts {
                            lines.extend(self.emit_stmt(s, ctx, false)?);
                        }
                        format!("{{ {} }}", lines.join(" "))
                    }
                };
                Ok(format!("move |{}| {}", ps.join(", "), body_str))
            }
            ExprKind::IsExpr { scrutinee, arms } => {
                let s_str = self.emit_expr(scrutinee, ctx, None)?;
                let mut parts = Vec::new();
                for arm in arms {
                    let pat = match &arm.pat {
                        MatchPattern::Variant {
                            qual,
                            name,
                            bindings,
                        } => {
                            let h = match qual {
                                Some(q) => format!("{}::{}", q.name, name.name),
                                None => name.name.clone(),
                            };
                            if bindings.is_empty() {
                                h
                            } else {
                                let bs: Vec<String> = bindings
                                    .iter()
                                    .map(|b| escape_rust_ident(&b.name))
                                    .collect();
                                format!("{}({})", h, bs.join(", "))
                            }
                        }
                        MatchPattern::IntLit(v) => v.to_string(),
                        MatchPattern::BoolLit(v) => v.to_string(),
                        MatchPattern::StrLit(v) => format!("{:?}", v),
                        MatchPattern::Else => "_".to_string(),
                    };
                    let body = match &arm.body {
                        AggArmBody::Expr(e) => self.emit_expr_owned(e, ctx, expected)?,
                        AggArmBody::Block(b) => {
                            let mut ls = Vec::new();
                            for st in &b.stmts {
                                ls.extend(self.emit_stmt(st, ctx, false)?);
                            }
                            format!("{{ {} }}", ls.join(" "))
                        }
                    };
                    parts.push(format!("{} => {}", pat, body));
                }
                Ok(format!("match {} {{ {} }}", s_str, parts.join(", ")))
            }
            ExprKind::TypeWordArg(w) => Ok(RType::from_type_word(*w, false).to_rust_storage()),
            _ => Ok("Default::default()".to_string()),
        }
    }

    fn emit_binary(
        &mut self,
        op: BinOp,
        lhs: &Expr,
        rhs: &Expr,
        ctx: &mut FnCtx,
        expected: Option<&RType>,
    ) -> Result<String, String> {
        let lty = self.guess_expr_type(lhs, &ctx.locals);
        let rty = self.guess_expr_type(rhs, &ctx.locals);
        if op == BinOp::Add && (lty.is_string_like() || rty.is_string_like()) {
            let concat_arg = |value: String, ty: RType| {
                if ty == RType::JsonValue {
                    format!("a2r_std::json_display(&({value}))")
                } else {
                    value
                }
            };
            let l = concat_arg(self.emit_expr(lhs, ctx, None)?, lty);
            let r = concat_arg(self.emit_expr(rhs, ctx, None)?, rty);
            return Ok(format!("format!(\"{{}}{{}}\", {}, {})", l, r));
        }
        if matches!(op, BinOp::Eq | BinOp::Ne) {
            if matches!(rhs.kind, ExprKind::NilLit) && (lty == RType::JsonValue || self.looks_dynamic_json(lhs, ctx)) {
                let l = self.emit_expr(lhs, ctx, None)?;
                return if op == BinOp::Eq {
                    Ok(format!("({}).is_null()", l))
                } else {
                    Ok(format!("!({}).is_null()", l))
                };
            }
            if matches!(lhs.kind, ExprKind::NilLit) && (rty == RType::JsonValue || self.looks_dynamic_json(rhs, ctx)) {
                let r = self.emit_expr(rhs, ctx, None)?;
                return if op == BinOp::Eq {
                    Ok(format!("({}).is_null()", r))
                } else {
                    Ok(format!("!({}).is_null()", r))
                };
            }
            if lty == RType::StringOwned && rty == RType::StrView {
                let l = self.emit_expr(lhs, ctx, None)?;
                let r = self.emit_expr(rhs, ctx, None)?;
                return Ok(format!("({}.as_str() {} {})", l, op.as_str(), r));
            }
            if lty == RType::StrView && rty == RType::StringOwned {
                let l = self.emit_expr(lhs, ctx, None)?;
                let r = self.emit_expr(rhs, ctx, None)?;
                return Ok(format!("({} {} {}.as_str())", l, op.as_str(), r));
            }
        }
        if op == BinOp::NullCoalesce {
            let l = self.emit_expr(lhs, ctx, None)?;
            let r = self.emit_expr_owned(rhs, ctx, expected)?;
            return Ok(format!("({}).unwrap_or_else(|| {})", l, r));
        }
        let l = if lty == RType::Char && rty == RType::I64 {
            self.emit_expr_owned(lhs, ctx, Some(&RType::I64))?
        } else {
            self.emit_expr(lhs, ctx, None)?
        };
        let r = if rty == RType::Char && lty == RType::I64 {
            self.emit_expr_owned(rhs, ctx, Some(&RType::I64))?
        } else {
            self.emit_expr(rhs, ctx, None)?
        };
        Ok(format!("({} {} {})", l, op.as_str(), r))
    }

    fn emit_call(&mut self, name: &str, args: &[Arg], ctx: &mut FnCtx) -> Result<String, String> {
        // PLAN-006/auto-pacs: AutoEdit's checked backend forwards these four
        // code-editor native intrinsics through bare names in `back/fsys.at`.
        // The VM invested these names in codegen; A2R's Web/Rust emitter must
        // project them to the host runtime's checked Rust wrappers as well.
        // Keep the bridge split-side-safe: the host runtime lives in auto-lang.
        let native_arity = match name {
            "diff_files" => Some(3usize),
            "diff_files_window" => Some(5usize),
            "diff_dirs" | "diff_snapshots" => Some(2usize),
            _ => None,
        };
        if let Some(arity) = native_arity {
            if args.len() != arity {
                return Err(format!(
                    "{}.at: {name} requires {arity} arguments (got {})",
                    self.module_name,
                    args.len()
                ));
            }
            let mut values = Vec::with_capacity(args.len());
            for arg in args {
                values.push(self.emit_expr(arg_expr(arg), ctx, None)?);
            }
            return Ok(format!(
                "auto_lang::a2r_std::diff::{name}({})",
                values.join(", ")
            ));
        }
        if name == "assert_eq"
            && !self.fn_sigs.contains_key(name)
            && !self.imported_items.contains(name)
            && !ctx.locals.contains_key(name)
        {
            let [left, right] = args else {
                return Err(format!("{}.at: assert_eq requires two arguments", self.module_name));
            };
            let left = self.emit_expr(arg_expr(left), ctx, None)?;
            let right = self.emit_expr(arg_expr(right), ctx, None)?;
            return Ok(format!("assert_eq!({left}, {right})"));
        }
        if let Some(supported) = self.rust_provider_calls.get(name).copied() {
            if !supported {
                return Err(format!("{}.at: web.foreign.unsupported-signature: {name}", self.module_name));
            }
            let [arg] = args else {
                return Err(format!("{}.at: web.foreign.arguments: {name} requires one text argument", self.module_name));
            };
            let expr = arg_expr(arg);
            let ty = self.guess_expr_type(expr, &ctx.locals);
            if !ty.is_string_like() && ty != RType::Unknown {
                return Err(format!("{}.at: web.foreign.arguments: {name} requires text", self.module_name));
            }
            let arg = self.emit_expr_as_arg(expr, ctx, Some(&RType::StrView))?;
            return Ok(format!("crate::__auto_web_provider::{}({arg})", escape_rust_ident(name)));
        }
        let declared = self.fn_sigs.contains_key(name)
            || self.imported_items.contains(name)
            || self.types.contains_key(name)
            || self.enums.contains(name)
            || ctx.locals.contains_key(name);
        if !declared && !BUILTIN_CALLABLES.contains(&name) {
            return Err(format!("{}.at: undefined function: {}", self.module_name, name));
        }
        if name == "print" && !declared {
            if args.is_empty() {
                return Ok("println!()".to_owned());
            }
            let mut format = Vec::with_capacity(args.len());
            let mut values = Vec::with_capacity(args.len());
            for arg in args {
                let value = arg_expr(arg);
                let ty = self.guess_expr_type(value, &ctx.locals);
                format.push(match ty {
                    RType::List(_) | RType::Option(_) | RType::User(_) | RType::Tuple(_)
                    | RType::Result(_) => "{:?}",
                    _ => "{}",
                });
                values.push(self.emit_expr(value, ctx, None)?);
            }
            return Ok(format!("println!({:?}, {})", format.join(" "), values.join(", ")));
        }
        if name == "type_of" && args.len() == 1 {
            let a = self.emit_expr(arg_expr(&args[0]), ctx, None)?;
            return Ok(format!("a2r_std::type_of(&({}))", a));
        }
        if name == "json_condition" && args.len() == 1 {
            let a = self.emit_expr(arg_expr(&args[0]), ctx, None)?;
            return Ok(format!("a2r_std::json_condition(&({}))", a));
        }
        if name == "bearer_token" && args.len() == 1 {
            let arg_e = arg_expr(&args[0]);
            let actual = self.guess_expr_type(arg_e, &ctx.locals);
            let a = self.emit_expr(arg_e, ctx, Some(&RType::StrView))?;
            if actual == RType::StringOwned {
                return Ok(format!("bearer_token({}.as_str())", a));
            }
            return Ok(format!("bearer_token({})", a));
        }
        let sig = self.fn_sigs.get(name).cloned();
        let mut arg_strs = Vec::with_capacity(args.len());
        for (i, a) in args.iter().enumerate() {
            arg_strs.push(self.emit_fn_arg(arg_expr(a), ctx, sig.as_ref(), i)?);
        }
        Ok(format!("{}({})", name, arg_strs.join(", ")))
    }

    fn emit_fn_arg(
        &mut self,
        arg: &Expr,
        ctx: &mut FnCtx,
        signature: Option<&FnSig>,
        index: usize,
    ) -> Result<String, String> {
        if signature.is_some_and(|s| s.mut_args.get(index).copied().unwrap_or(false))
            && !matches!(arg.kind, ExprKind::MutArg { .. })
        {
            return Ok(format!("&mut {}", self.emit_expr(arg, ctx, None)?));
        }
        self.emit_expr_as_arg(arg, ctx, signature.and_then(|s| s.params.get(index)))
    }

    fn emit_json_as_bool(
        &mut self,
        value: &Expr,
        ctx: &mut FnCtx,
        expected: Option<&RType>,
    ) -> Result<String, String> {
        let value = self.emit_expr(value, ctx, None)?;
        let projected =
            format!("if a2r_std::json::as_bool(&({value})) {{ 1_i64 }} else {{ 0_i64 }}");
        self.record_stdlib_call("json", "JsonValue.as_bool", projected.clone());
        // The numeric projection is the public API. Keep existing predicate
        // call sites working when the surrounding expression demands bool.
        let expression = if expected == Some(&RType::Bool) {
            format!("(({projected}) != 0)")
        } else {
            format!("({projected})")
        };
        Ok(expression)
    }

    fn emit_json_value_call(
        &mut self,
        method: &str,
        args: &[Arg],
        ctx: &mut FnCtx,
    ) -> Result<String, String> {
        let (value, argument) = match (method, args) {
            ("get" | "get_at", [value, argument]) => (value, Some(argument)),
            ("encode" | "as_string" | "as_int" | "len", [value]) => (value, None),
            _ => return Err(format!("invalid arguments for json.{method}")),
        };
        let value = self.emit_expr(arg_expr(value), ctx, None)?;
        let mut arguments = format!("&({value})");
        if let Some(argument) = argument {
            let argument = self.emit_expr(arg_expr(argument), ctx, None)?;
            if method == "get_at" {
                arguments.push_str(&format!(", usize::try_from({argument}).unwrap_or(usize::MAX)"));
            } else {
                arguments.push_str(&format!(", &({argument})"));
            }
        }
        let call = format!("a2r_std::json::{method}({arguments})");
        let symbol = if method == "encode" {
            method.to_owned()
        } else {
            format!("JsonValue.{method}")
        };
        if matches!(method, "get" | "get_at") {
            // The verified lookup returns a borrowed nullable Value. Materialize
            // an owned Value for the Auto expression using Rust's Clone.
            self.record_stdlib_call("json", &symbol, call.clone());
            return Ok(format!("{call}.clone()"));
        }
        let emitted = if method == "len" { format!("({call} as i64)") } else { call };
        self.record_stdlib_call("json", &symbol, emitted.clone());
        Ok(emitted)
    }

    fn emit_method_call(
        &mut self,
        recv: &Expr,
        method: &str,
        args: &[Arg],
        ctx: &mut FnCtx,
        expected: Option<&RType>,
    ) -> Result<String, String> {
        let r_ty = self.guess_expr_type(recv, &ctx.locals);
        let global = match &recv.kind {
            ExprKind::Var(id) => self.visible_global(&id.name, ctx).cloned(),
            _ => None,
        };
        if matches!(method, "str" | "to_str") && args.is_empty() && r_ty.is_copy() && r_ty != RType::Unit {
            let value = self.emit_expr(recv, ctx, None)?;
            return Ok(format!("({value}).to_string()"));
        }
        if let RType::List(elem) = &r_ty {
            // Evaluate each argument before acquiring the list lock. Bound
            // the guard to a statement even in f(xs.get(i), xs.get(j)).
            let list = |emitter: &mut Self, ctx: &mut FnCtx| match &global {
                Some(g) => Ok(format!("{}.lock().unwrap()", g.rust_ident)),
                None => emitter.emit_expr(recv, ctx, None),
            };
            match (method, args) {
                ("clone", []) if global.is_some() => {
                    // A global read is already an owned copy with a scoped guard.
                    return self.emit_expr(recv, ctx, None);
                }
                ("len", []) if global.is_some() => {
                    let base = list(self, ctx)?;
                    return Ok(format!("{{ let n = {base}.len() as i64; n }}"));
                }
                ("get", [i]) => {
                    let base = list(self, ctx)?;
                    let i = self.emit_expr(arg_expr(i), ctx, None)?;
                    let clone = if elem.is_copy() { "" } else { ".clone()" };
                    return Ok(if global.is_some() {
                        format!("{{ let index = ({i}) as usize; let value = {base}[index]{clone}; value }}")
                    } else {
                        format!("({base})[({i}) as usize]{clone}")
                    });
                }
                ("set", [i, value]) if matches!(recv.kind, ExprKind::Var(_)) => {
                    let base = list(self, ctx)?;
                    let i = self.emit_expr(arg_expr(i), ctx, None)?;
                    let v = self.emit_expr_owned(arg_expr(value), ctx, Some(elem))?;
                    // Use a match to avoid capturing local identifiers in the
                    // argument expressions and assign only to the real list.
                    return Ok(format!(
                        "match ({{ let i = ({i}) as usize; i }}, {{ let v = {v}; v }}, &mut ({base})[..]) {{ (idx, val, list) => list[idx] = val }}"
                    ));
                }
                ("push", [value]) if global.is_some() => {
                    let base = list(self, ctx)?;
                    let v = self.emit_expr_owned(arg_expr(value), ctx, Some(elem))?;
                    return Ok(format!("{{ let value = {v}; {base}.push(value); }}"));
                }
                _ => {}
            }
        }
        // Generic `List<T>.new(...)`
        if let ExprKind::GenericType { name, args: targs } = &recv.kind {
            if name.name == "List" && method == "new" {
                let elem_ty = targs
                    .first()
                    .map(|a| RType::from_type_ann(a, false))
                    .unwrap_or(RType::JsonValue);
                if args.is_empty() {
                    return Ok(format!("Vec::<{}>::new()", elem_ty.to_rust_storage()));
                }
                let list_exp = RType::List(Box::new(elem_ty));
                return self.emit_expr(arg_expr(&args[0]), ctx, Some(&list_exp));
            }
        }
        // Static stdlib / imported module receiver (`Env.get(...)`, `sqlite.open(...)`, `fs.mkdir_all(...)`, `db.create_todo(...)`)
        if let ExprKind::Var(mod_id) = &recv.kind {
            let mod_raw = mod_id.name.as_str();
            if mod_raw == "Regex"
                && !ctx.locals.contains_key(mod_raw)
                && !self.globals.contains_key(mod_raw)
                && !self.imported_items.contains(mod_raw)
                && matches!(method, "test" | "replace")
            {
                let count = if method == "test" { 2 } else { 4 };
                if args.len() != count {
                    return Err(format!("Regex.{method} expects {count} arguments"));
                }
                let operands = args.iter()
                    .map(|a| self.emit_expr_as_arg(arg_expr(a), ctx, Some(&RType::StrView)))
                    .collect::<Result<Vec<_>, _>>()?;
                return Ok(format!("a2r_std::re::{method}({})", operands.join(", ")));
            }
            if matches!(mod_raw, "File" | "file")
                && !ctx.locals.contains_key(mod_raw)
                && !self.globals.contains_key(mod_raw)
                && !self.imported_items.contains(mod_raw)
            {
                let adapted = match (method, args) {
                    ("delete" | "exists" | "is_dir" | "create_dir" | "read_text" | "size", [path]) => Some(format!(
                        "a2r_std::fs::{method}({})",
                        self.emit_expr_as_arg(arg_expr(path), ctx, Some(&RType::StrView))?,
                    )),
                    ("write_text", [path, content]) => Some(format!(
                        "a2r_std::fs::write_text({}, {})",
                        self.emit_expr_as_arg(arg_expr(path), ctx, Some(&RType::StrView))?,
                        self.emit_expr_as_arg(arg_expr(content), ctx, Some(&RType::StrView))?,
                    )),
                    ("read_text_range", [path, offset, limit]) => Some(format!(
                        "a2r_std::fs::read_text_range({}, ({}).try_into().unwrap_or(usize::MAX), ({}).try_into().unwrap_or(usize::MAX))",
                        self.emit_expr_as_arg(arg_expr(path), ctx, Some(&RType::StrView))?,
                        self.emit_expr(arg_expr(offset), ctx, None)?,
                        self.emit_expr(arg_expr(limit), ctx, None)?,
                    )),
                    ("copy", [src, dst]) => Some(format!(
                        "a2r_std::fs::copy_int({}, {})",
                        self.emit_expr_as_arg(arg_expr(src), ctx, Some(&RType::StrView))?,
                        self.emit_expr_as_arg(arg_expr(dst), ctx, Some(&RType::StrView))?,
                    )),
                    ("read_bytes", [path]) => Some(format!(
                        "a2r_std::fs::read_int_bytes({})",
                        self.emit_expr_as_arg(arg_expr(path), ctx, Some(&RType::StrView))?,
                    )),
                    ("write_bytes", [path, bytes]) => Some(format!(
                        "a2r_std::fs::write_int_bytes({}, &({}))",
                        self.emit_expr_as_arg(arg_expr(path), ctx, Some(&RType::StrView))?,
                        self.emit_expr(arg_expr(bytes), ctx, None)?,
                    )),
                    _ => None,
                };
                if let Some(adapted) = adapted {
                    return Ok(adapted);
                }
            }
            if STDLIB_MODULES.contains(&mod_raw)
                && !ctx.locals.contains_key(mod_raw)
                && !self.globals.contains_key(mod_raw)
            {
                let std_mod = match mod_raw {
                    "Env" => "env",
                    "Hash" => "hash",
                    "Time" => "time",
                    _ => mod_raw,
                };
                if std_mod == "str" && method == "uuid" && args.is_empty() {
                    return Ok("a2r_std::uuid()".to_string());
                }
                if std_mod == "fs" {
                    match (method, args) {
                        ("tree", [root, depth]) => return Ok(format!(
                            "a2r_std::fs::tree({}, ({}) as i32)",
                            self.emit_expr_as_arg(arg_expr(root), ctx, Some(&RType::StrView))?,
                            self.emit_expr(arg_expr(depth), ctx, None)?,
                        )),
                        ("read_bytes", [path]) => return Ok(format!(
                            "a2r_std::fs::read_int_bytes({})",
                            self.emit_expr_as_arg(arg_expr(path), ctx, Some(&RType::StrView))?,
                        )),
                        ("write_bytes", [path, bytes]) => return Ok(format!(
                            "a2r_std::fs::write_int_bytes({}, &({}))",
                            self.emit_expr_as_arg(arg_expr(path), ctx, Some(&RType::StrView))?,
                            self.emit_expr(arg_expr(bytes), ctx, None)?,
                        )),
                        _ => {}
                    }
                }
                if std_mod == "time" && method == "sleep_ms" && args.len() == 1 {
                    return Ok(format!(
                        "a2r_std::time::sleep_ms(({}).max(0) as u64)",
                        self.emit_expr(arg_expr(&args[0]), ctx, None)?,
                    ));
                }
                if std_mod == "http" && method == "post" && args.len() == 2 {
                    let url = self.emit_expr_as_arg(arg_expr(&args[0]), ctx, Some(&RType::StrView))?;
                    let body = self.emit_expr_as_arg(arg_expr(&args[1]), ctx, Some(&RType::StrView))?;
                    let call = format!("a2r_std::http::post_response({url}, {body})");
                    self.record_stdlib_call("http", "post", call.clone());
                    return Ok(call);
                }
                if std_mod == "json" && method == "as_bool" {
                    let [value] = args else {
                        return Err("json.as_bool expects one argument".to_string());
                    };
                    return self.emit_json_as_bool(arg_expr(value), ctx, expected);
                }
                if std_mod == "json" && method == "has_key" {
                    let [value, key] = args else {
                        return Err("json.has_key expects two arguments".to_string());
                    };
                    let val_s = self.emit_expr(arg_expr(value), ctx, None)?;
                    let key_s = self.emit_expr_as_arg(arg_expr(key), ctx, Some(&RType::StrView))?;
                    let projected = format!(
                        "if a2r_std::json::has_key(&({val_s}), {key_s}) {{ 1_i64 }} else {{ 0_i64 }}"
                    );
                    self.record_stdlib_call("json", "JsonValue.has_key", projected.clone());
                    let expr = if expected == Some(&RType::Bool) {
                        format!("(({projected}) != 0)")
                    } else {
                        format!("({projected})")
                    };
                    return Ok(expr);
                }
                if std_mod == "json" && method == "parse" && args.len() == 1 {
                    let input = self.emit_expr_as_arg(arg_expr(&args[0]), ctx, Some(&RType::StrView))?;
                    let call = format!("a2r_std::json::parse({input})");
                    self.record_stdlib_call("json", "parse", call.clone());
                    return Ok(call);
                }
                if std_mod == "json" && method == "type_of" && args.len() == 1 {
                    let input = self.emit_expr_as_arg(arg_expr(&args[0]), ctx, Some(&RType::StrView))?;
                    return Ok(format!("a2r_std::json::type_of_str({input})"));
                }
                if std_mod == "json" && method == "stringify" && args.len() == 1 {
                    let input = self.emit_expr(arg_expr(&args[0]), ctx, None)?;
                    return Ok(format!("a2r_std::json::stringify(&({input}))"));
                }
                if std_mod == "json"
                    && matches!(method, "encode" | "get" | "get_at" | "as_string" | "as_int" | "len" | "keys")
                {
                    let first_is_str = args
                        .first()
                        .map(|a| {
                            matches!(
                                self.guess_expr_type(arg_expr(a), &ctx.locals),
                                RType::StringOwned | RType::StrView
                            )
                        })
                        .unwrap_or(false);
                    if first_is_str {
                        match (method, args) {
                            ("get", [s, k]) => {
                                let s = self.emit_expr_as_arg(arg_expr(s), ctx, Some(&RType::StrView))?;
                                let k = self.emit_expr_as_arg(arg_expr(k), ctx, Some(&RType::StrView))?;
                                return Ok(format!("a2r_std::json::get_frag_str({s}, {k})"));
                            }
                            ("get_at", [s, idx]) => {
                                let s = self.emit_expr_as_arg(arg_expr(s), ctx, Some(&RType::StrView))?;
                                let idx = self.emit_expr(arg_expr(idx), ctx, None)?;
                                return Ok(format!("a2r_std::json::get_at_frag_str({s}, ({idx}) as i64)"));
                            }
                            ("len", [s]) => {
                                let s = self.emit_expr_as_arg(arg_expr(s), ctx, Some(&RType::StrView))?;
                                return Ok(format!("(a2r_std::json::len_str({s}) as i64)"));
                            }
                            ("keys", [s]) => {
                                let s = self.emit_expr_as_arg(arg_expr(s), ctx, Some(&RType::StrView))?;
                                return Ok(format!("a2r_std::json::keys_str({s})"));
                            }
                            _ => {}
                        }
                    }
                    if method != "keys" {
                        return self.emit_json_value_call(method, args, ctx);
                    }
                }
                let mut arg_strs = Vec::with_capacity(args.len());
                if std_mod == "json" && matches!(method, "len" | "as_int" | "encode") && args.len() == 1 {
                    let arg = self.emit_expr(arg_expr(&args[0]), ctx, None)?;
                    arg_strs.push(format!("&({arg})"));
                } else if std_mod == "http" && method.starts_with("upload_") {
                    for (idx, a) in args.iter().enumerate() {
                        let arg_e = arg_expr(a);
                        if idx == 0 && matches!(method, "upload_metadata" | "upload_receive" | "upload_commit" | "upload_reject") {
                            if let ExprKind::Var(id) = &arg_e.kind {
                                ctx.consume_use(&id.name);
                            }
                            let s = self.emit_expr(arg_e, ctx, None)?;
                            if method == "upload_metadata" {
                                arg_strs.push(format!("&{s}"));
                            } else {
                                arg_strs.push(s);
                            }
                        } else {
                            arg_strs.push(self.emit_expr_as_arg(arg_e, ctx, None)?);
                        }
                    }
                } else {
                    for a in args {
                        let arg_e = arg_expr(a);
                        let actual = self.guess_expr_type(arg_e, &ctx.locals);
                        let exp = if actual.is_string_like() || (std_mod == "json" && method == "parse") {
                            Some(&RType::StrView)
                        } else {
                            None
                        };
                        arg_strs.push(self.emit_expr_as_arg(arg_e, ctx, exp)?);
                    }
                }
                if std_mod == "http" && method == "post_bearer" {
                    let args = arg_strs.join(", ");
                    let request = if ctx.async_ctx {
                        format!("a2r_std::http::post_bearer({args}).await")
                    } else {
                        format!("a2r_std::http::post_bearer_sync({args})")
                    };
                    let emitted = format!(
                        "{{ let __response = {request}; a2r_std::http::set_last_status(__response.0); __response.1 }}"
                    );
                    self.record_stdlib_call(std_mod, method, emitted.clone());
                    return Ok(emitted);
                }
                if std_mod == "http" && method == "last_status" && args.is_empty() {
                    let emitted = "(a2r_std::http::last_status() as i64)".to_owned();
                    self.record_stdlib_call("http", "last_status", emitted.clone());
                    return Ok(emitted);
                }
                let base_call = if std_mod == "sqlite" && method == "open" {
                    format!("a2r_std::sqlite::open({})", arg_strs.join(", "))
                } else {
                    format!("a2r_std::{}::{}({})", std_mod, method, arg_strs.join(", "))
                };
                if std_mod == "http"
                    && matches!(method, "upload_receive" | "upload_commit" | "upload_reject")
                    && !ctx.async_ctx
                {
                    return Err(format!(
                        "{}.at: http.{method} requires an async context",
                        self.module_name
                    ));
                }
                let needs_await = ctx.async_ctx
                    && std_mod == "http"
                    && matches!(
                        method,
                        "upload_receive"
                            | "upload_commit"
                            | "upload_reject"
                            | "post_sync"
                            | "get_sync"
                            | "post_bearer_sync"
                            | "post"
                            | "get_stream"
                            | "post_stream"
                            | "post_stream_with_headers"
                            | "stream_next"
                    );
                let emitted = if needs_await {
                    format!("{base_call}.await")
                } else {
                    base_call
                };
                self.record_stdlib_call(std_mod, method, emitted.clone());
                if std_mod == "json" && method == "len" {
                    return Ok(format!("({emitted} as i64)"));
                }
                return Ok(emitted);
            }
            if self.bare_crate_uses.contains(mod_raw) && !ctx.locals.contains_key(mod_raw) {
                let mut arg_strs = Vec::with_capacity(args.len());
                for a in args {
                    arg_strs.push(self.emit_expr_as_arg(arg_expr(a), ctx, None)?);
                }
                return Ok(format!("{}::{}({})", mod_raw, method, arg_strs.join(", ")));
            }
            if self.imported_items.contains(mod_raw) && !ctx.locals.contains_key(mod_raw) {
                let sig = self.companion_fn_sig(mod_raw, method).cloned();
                let mut arg_strs = Vec::with_capacity(args.len());
                for (index, arg) in args.iter().enumerate() {
                    let rendered = if let Some(sig) = &sig {
                        self.emit_fn_arg(arg_expr(arg), ctx, Some(sig), index)?
                    } else {
                        self.emit_expr_as_arg(arg_expr(arg), ctx, Some(&RType::StrView))?
                    };
                    arg_strs.push(rendered);
                }
                return Ok(format!("crate::{}::{}({})", mod_raw, method, arg_strs.join(", ")));
            }
            if let Some(g) = global {
                let mut arg_strs = Vec::with_capacity(args.len());
                for a in args {
                    let arg_exp = match (&g.ty, method) {
                        (RType::List(elem), "push") => Some(elem.as_ref()),
                        _ => None,
                    };
                    arg_strs.push(self.emit_expr_as_arg(arg_expr(a), ctx, arg_exp)?);
                }
                if method == "len" && args.is_empty() {
                    return Ok(format!("({}.lock().unwrap().len() as i64)", g.rust_ident));
                }
                return Ok(format!(
                    "{}.lock().unwrap().{}({})",
                    g.rust_ident,
                    method,
                    arg_strs.join(", ")
                ));
            }
        }

        if r_ty == RType::JsonValue && method == "as_bool" {
            if !args.is_empty() {
                return Err("JsonValue.as_bool expects no arguments".to_string());
            }
            return self.emit_json_as_bool(recv, ctx, expected);
        }
        if r_ty == RType::JsonValue && method == "contains" && args.len() == 1 {
            let r_str = self.emit_expr(recv, ctx, None)?;
            let needle = self.emit_expr_as_arg(arg_expr(&args[0]), ctx, Some(&RType::StrView))?;
            return Ok(format!(
                "({r_str}).as_str().map(|s| s.contains({needle})).unwrap_or(false)"
            ));
        }
        let r_str = self.emit_expr(recv, ctx, None)?;
        match method {
            "as" if r_ty == RType::Char && args.len() == 1
                && matches!(&arg_expr(&args[0]).kind, ExprKind::TypeWordArg(TypeWord::Int | TypeWord::I64)) =>
            {
                Ok(format!("({r_str} as u32 as i64)"))
            }
            "as" if args.len() == 1 && matches!(arg_expr(&args[0]).kind, ExprKind::TypeWordArg(_)) => {
                let target = self.emit_expr(arg_expr(&args[0]), ctx, None)?;
                Ok(format!("(({r_str}) as {target})"))
            }
            "sub" if r_ty.is_string_like() && args.len() == 2 => {
                let start = self.emit_expr(arg_expr(&args[0]), ctx, None)?;
                let end = self.emit_expr(arg_expr(&args[1]), ctx, None)?;
                Ok(format!("a2r_std::str::str_slice(&({r_str}), {start}, {end})"))
            }
            "substr" if args.len() == 2 && r_ty.is_string_like() => {
                let from = self.emit_expr(arg_expr(&args[0]), ctx, None)?;
                let len = self.emit_expr(arg_expr(&args[1]), ctx, None)?;
                Ok(format!(
                    "({r_str}).chars().skip(({from}).max(0) as usize).take(({len}).max(0) as usize).collect::<String>()"
                ))
            }
            "find" if args.len() == 1 && r_ty.is_string_like() => {
                let needle = self.emit_expr_as_arg(arg_expr(&args[0]), ctx, Some(&RType::StrView))?;
                Ok(format!("a2r_std::str::str_find(&({r_str}), {needle})"))
            }
            "find" if args.len() == 2 && r_ty.is_string_like() => {
                let needle = self.emit_expr_as_arg(arg_expr(&args[0]), ctx, Some(&RType::StrView))?;
                let offset = self.emit_expr(arg_expr(&args[1]), ctx, None)?;
                Ok(format!("a2r_std::str::str_find_from(&({r_str}), {needle}, {offset})"))
            }
            "byte_len" if args.is_empty() && r_ty.is_string_like() => Ok(format!("a2r_std::str::str_byte_len(&({r_str}))")),
            "lower" if args.is_empty() && r_ty.is_string_like() => Ok(format!("({r_str}).to_lowercase()")),
            "to_int" if args.is_empty() && r_ty.is_string_like() => Ok(format!("({r_str}).trim().parse::<i64>().unwrap_or_default()")),
            "len" if args.is_empty() => {
                let base = if r_str.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                    r_str.clone()
                } else {
                    format!("({r_str})")
                };
                if r_ty == RType::JsonValue {
                    Ok(format!("(a2r_std::json::len(&{base}) as i64)"))
                } else if r_ty.is_string_like() {
                    Ok(format!("(({}).chars().count() as i64)", base))
                } else {
                    Ok(format!("({base}.len() as i64)"))
                }
            }
            "char_at" if args.len() == 1 => {
                let idx = self.emit_expr(arg_expr(&args[0]), ctx, None)?;
                Ok(format!(
                    "(({}).chars().nth(({}) as usize).map(|c| c as i64).unwrap_or(0))",
                    r_str, idx
                ))
            }
            "to_codepoint" if args.is_empty() => Ok(format!("(({r_str}) as i64)")),
            "slice" if args.len() == 2 => {
                let a = self.emit_expr(arg_expr(&args[0]), ctx, None)?;
                let b = self.emit_expr(arg_expr(&args[1]), ctx, None)?;
                Ok(format!(
                    "({}).chars().skip(({}).max(0) as usize).take((({}) - ({})).max(0) as usize).collect::<String>()",
                    r_str, a, b, a
                ))
            }
            "parse" if args.is_empty() => {
                let target = match expected {
                    Some(RType::I32) => "i32",
                    Some(RType::F64) => "f64",
                    Some(RType::F32) => "f32",
                    _ => "i64",
                };
                Ok(format!("({}).trim().parse::<{}>().unwrap_or_default()", r_str, target))
            }
            "to_string" if args.is_empty() => Ok(format!("({}).to_string()", r_str)),
            "clone" if args.is_empty() => Ok(format!("({}).clone()", r_str)),
            "push" if args.len() == 1 => {
                let elem_exp = match r_ty {
                    RType::List(inner) => Some(*inner),
                    _ => None,
                };
                let v = self.emit_expr_owned(arg_expr(&args[0]), ctx, elem_exp.as_ref())?;
                Ok(format!("{}.push({})", r_str, v))
            }
            "exec" | "query" if args.len() == 1 => {
                let sql = self.emit_expr_as_arg(arg_expr(&args[0]), ctx, Some(&RType::StrView))?;
                Ok(format!("{}.{}({})", r_str, method, sql))
            }
            "contains" | "starts_with" | "ends_with" if args.len() == 1 => {
                let pat = self.emit_expr_as_arg(arg_expr(&args[0]), ctx, Some(&RType::StrView))?;
                Ok(format!("{}.{}({})", r_str, method, pat))
            }
            "trim" | "to_lowercase" | "to_uppercase" if args.is_empty() => {
                let suffix = if method == "trim" { ".to_string()" } else { "" };
                Ok(format!("{}.{}(){}", r_str, method, suffix))
            }
            "replace" if args.len() == 2 => {
                let a = self.emit_expr_as_arg(arg_expr(&args[0]), ctx, Some(&RType::StrView))?;
                let b = self.emit_expr_as_arg(arg_expr(&args[1]), ctx, Some(&RType::StrView))?;
                Ok(format!("{}.replace({}, {})", r_str, a, b))
            }
            "split" if args.len() == 1 => {
                let sep = self.emit_expr_as_arg(arg_expr(&args[0]), ctx, Some(&RType::StrView))?;
                Ok(format!(
                    "{}.split({}).map(|s| s.to_string()).collect::<Vec<String>>()",
                    r_str, sep
                ))
            }
            other => {
                let mut arg_strs = Vec::with_capacity(args.len());
                for a in args {
                    arg_strs.push(self.emit_expr_as_arg(arg_expr(a), ctx, None)?);
                }
                Ok(format!("{}.{}({})", r_str, other, arg_strs.join(", ")))
            }
        }
    }

    fn resolve_assign_target_type(
        &self,
        base: &str,
        path: &[ace_core::source::ast::Ident],
        ctx: &FnCtx,
    ) -> Option<RType> {
        let mut cur = ctx
            .locals
            .get(base)
            .cloned()
            .or_else(|| self.globals.get(base).map(|g| g.ty.clone()))?;
        for seg in path {
            if let RType::User(ref tname) = cur {
                if let Some(fields) = self.types.get(tname) {
                    if let Some((_, ft)) = fields.iter().find(|(n, _)| n == &seg.name) {
                        cur = ft.clone();
                        continue;
                    }
                }
            }
            return None;
        }
        Some(cur)
    }

    fn companion_fn_sig(&self, module: &str, method: &str) -> Option<&FnSig> {
        self.companion_fn_sigs.get(module)?.get(method)
    }

    fn is_async_call(&self, expression: &Expr, ctx: &FnCtx) -> bool {
        let signature = match &expression.kind {
            ExprKind::Call { callee, .. } if !ctx.locals.contains_key(&callee.name) => {
                self.fn_sigs.get(&callee.name)
            }
            ExprKind::Method { recv, name, .. } | ExprKind::MethodCall { recv, name, .. } => {
                match &recv.kind {
                    ExprKind::Var(module) if !ctx.locals.contains_key(&module.name) => {
                        self.companion_fn_sig(&module.name, &name.name)
                    }
                    _ => None,
                }
            }
            _ => None,
        };
        signature.is_some_and(|sig| sig.is_async)
    }
    fn guess_expr_type(&self, expr: &Expr, locals: &HashMap<String, RType>) -> RType {
        match &expr.kind {
            ExprKind::IntLit(_) => RType::I64,
            ExprKind::BoolLit(_) => RType::Bool,
            ExprKind::StrLit(_) => RType::StrView,
            ExprKind::CharLit(_) => RType::Char,
            ExprKind::NilLit => RType::JsonValue,
            ExprKind::TypedLit { ty, .. } => RType::from_type_word(*ty, false),
            ExprKind::Var(id) => locals
                .get(&id.name)
                .cloned()
                .or_else(|| self.globals.get(&id.name).map(|g| g.ty.clone()))
                .unwrap_or(RType::Unknown),
            ExprKind::CtorNamed { ty, .. } => RType::User(ty.name.clone()),
            ExprKind::Call { callee, .. } => {
                if let Some(sig) = self.fn_sigs.get(&callee.name) {
                    return sig.ret.clone();
                }
                if callee.name == "type_of" || callee.name == "bearer_token" {
                    return RType::StringOwned;
                }
                RType::Unknown
            }
            ExprKind::Method { recv, name, args } | ExprKind::MethodCall { recv, name, args, .. } => {
                if let ExprKind::GenericType { name: gname, args } = &recv.kind {
                    if gname.name == "List" && name.name == "new" {
                        let inner = args
                            .first()
                            .map(|a| RType::from_type_ann(a, false))
                            .unwrap_or(RType::JsonValue);
                        return RType::List(Box::new(inner));
                    }
                }
                if let ExprKind::Var(m) = &recv.kind {
                    if !locals.contains_key(&m.name) && !self.globals.contains_key(&m.name) {
                        if let Some(sig) = self.companion_fn_sig(&m.name, &name.name) {
                            return sig.ret.clone();
                        }
                        if !self.imported_items.contains(&m.name) {
                            match (m.name.as_str(), name.name.as_str()) {
                                ("Regex", "test") => return RType::Bool,
                                ("Regex", "replace") => return RType::StringOwned,
                                ("File" | "file" | "fs", "read_bytes") => {
                                    return RType::List(Box::new(RType::I64));
                                }
                                ("File" | "file" | "fs", "write_bytes") => return RType::I64,
                                _ => {}
                            }
                        }
                    }
                    match (m.name.as_str(), name.name.as_str()) {
                        ("json", "parse") => return RType::JsonValue,
                        ("json", "parse_opt") => return RType::Option(Box::new(RType::JsonValue)),
                        ("json", method)
                            if !locals.contains_key("json") && !self.globals.contains_key("json") =>
                        {
                            match method {
                                "get" | "get_at" => {
                                    let first_is_str = args
                                        .first()
                                        .map(|a| {
                                            matches!(
                                                self.guess_expr_type(arg_expr(a), locals),
                                                RType::StringOwned | RType::StrView
                                            )
                                        })
                                        .unwrap_or(false);
                                    return if first_is_str {
                                        RType::StringOwned
                                    } else {
                                        RType::JsonValue
                                    };
                                }
                                "keys" => return RType::List(Box::new(RType::StringOwned)),
                                "has_key" | "as_bool" | "as_int" | "len" => return RType::I64,
                                "as_string" | "encode" | "stringify" | "type_of" => {
                                    return RType::StringOwned
                                }
                                _ => {}
                            }
                        }
                        ("sqlite", "open") => return RType::SqliteDb,
                        ("fs", "delete" | "create_dir" | "metadata" | "mtime" | "size" | "write_text")
                        | ("File" | "file", "delete" | "create_dir" | "size" | "write_text") => {
                            return RType::I64
                        }
                        ("fs", "is_dir" | "exists" | "write" | "rename" | "copy_recursive" | "remove_dir" | "remove_dir_all")
                        | ("File" | "file", "is_dir" | "exists") => return RType::Bool,
                        ("fs", "read_dir" | "canonical" | "parent" | "join" | "read_text" | "read_text_range" | "tree" | "file_identity")
                        | ("File" | "file", "read_text" | "read_text_range") => {
                            return RType::StringOwned
                        }
                        ("time", "now_sec" | "now_ms") => return RType::I64,
                        ("time", "local_timestamp") => return RType::StringOwned,
                        ("Hash" | "hash", "file_sha256") => return RType::StringOwned,
                        ("Env" | "env", "get" | "get_or" | "local_data_dir")
                        | ("rand", "secure_hex")
                        | ("str", "uuid") => return RType::StringOwned,
                        ("http", "upload_metadata" | "post_bearer" | "post_json") => {
                            return RType::StringOwned
                        }
                        ("http", "get" | "put" | "delete" | "post_json_reply") => {
                            return RType::User("Response".to_string())
                        }
                        ("http", "post") if args.len() == 2 => {
                            return RType::User("Response".to_string())
                        }
                        _ => {}
                    }
                }
                match name.name.as_str() {
                    "as" if args.len() == 1
                        && self.guess_expr_type(recv, locals) == RType::Char
                        && matches!(&arg_expr(&args[0]).kind, ExprKind::TypeWordArg(TypeWord::Int | TypeWord::I64)) =>
                    {
                        RType::I64
                    }
                    "as_bool" if self.guess_expr_type(recv, locals) == RType::JsonValue => RType::I64,
                    "exec" if self.guess_expr_type(recv, locals) == RType::SqliteDb => RType::I64,
                    "len" | "byte_len" | "char_at" | "to_codepoint" | "parse" | "find" | "to_int" => RType::I64,
                    "slice" | "sub" | "substr" | "to_string" | "trim" | "lower" | "to_lowercase" | "to_uppercase" | "replace" => {
                        RType::StringOwned
                    }
                    "get" => match self.guess_expr_type(recv, locals) {
                        RType::List(elem) => *elem,
                        _ => RType::Unknown,
                    },
                    "str" | "to_str" if self.guess_expr_type(recv, locals).is_copy() => {
                        RType::StringOwned
                    }
                    "status" if self.guess_expr_type(recv, locals) == RType::User("Response".to_string()) => RType::I64,
                    "body" if self.guess_expr_type(recv, locals) == RType::User("Response".to_string()) => RType::StringOwned,
                    "split" => RType::List(Box::new(RType::StringOwned)),
                    "contains" | "starts_with" | "ends_with" => RType::Bool,
                    "clone" => self.guess_expr_type(recv, locals),
                    _ => RType::Unknown,
                }
            }
            ExprKind::Index { base, .. } => match self.guess_expr_type(base, locals) {
                RType::List(inner) => *inner,
                RType::JsonValue => RType::JsonValue,
                _ => RType::Unknown,
            },
            ExprKind::Field { base, name } => match self.guess_expr_type(base, locals) {
                RType::JsonValue => RType::JsonValue,
                RType::User(ref tname) => self
                    .types
                    .get(tname)
                    .and_then(|fs| fs.iter().find(|(n, _)| n == &name.name))
                    .map(|(_, t)| t.clone())
                    .unwrap_or(RType::Unknown),
                _ => RType::Unknown,
            },
            ExprKind::Binary { op, lhs, rhs } => match op {
                BinOp::Eq
                | BinOp::Ne
                | BinOp::Lt
                | BinOp::Le
                | BinOp::Gt
                | BinOp::Ge
                | BinOp::And
                | BinOp::Or => RType::Bool,
                BinOp::Add => {
                    let l = self.guess_expr_type(lhs, locals);
                    let r = self.guess_expr_type(rhs, locals);
                    if l.is_string_like() || r.is_string_like() {
                        RType::StringOwned
                    } else if l != RType::Unknown {
                        l
                    } else {
                        r
                    }
                }
                _ => self.guess_expr_type(lhs, locals),
            },
            ExprKind::ArrayLit(elems) => {
                let inner = elems
                    .first()
                    .map(|e| self.guess_expr_type(e, locals))
                    .unwrap_or(RType::Unknown);
                RType::List(Box::new(match inner {
                    RType::StrView => RType::StringOwned,
                    other => other,
                }))
            }
            ExprKind::If { then, .. } => self.guess_expr_type(then, locals),
            _ => RType::Unknown,
        }
    }
}

// The ordinary package projector wraps a declared `~T` body in a scheduler
// thunk. Rust's async function supplies the same deferred function body.
fn declared_async_body(function: &FnItem) -> Option<&Block> {
    if !matches!(&function.ret.kind, TypeRef::Generic { name, .. } if name.name == "Future") {
        return None;
    }
    let [Stmt::Return { value, .. }] = function.body.stmts.as_slice() else {
        return None;
    };
    let ExprKind::Call { callee, args } = &value.kind else { return None };
    if callee.name != "__sched_future" || value.span != function.span {
        return None;
    }
    let [Arg::Pos(thunk)] = args.as_slice() else { return None };
    let ExprKind::Closure { move_capture: true, params, body, .. } = &thunk.kind else {
        return None;
    };
    match body.as_ref() {
        ClosureBody::Block(block) if params.is_empty() => Some(block),
        _ => None,
    }
}

struct FnCtx {
    locals: HashMap<String, RType>,
    mutated_vars: HashSet<String>,
    remaining: HashMap<String, usize>,
    ret_ty: RType,
    try_depth: usize,
    loop_depth: usize,
    is_expr_tail: bool,
    async_ctx: bool,
}

impl FnCtx {
    fn empty() -> Self {
        Self {
            locals: HashMap::new(),
            mutated_vars: HashSet::new(),
            remaining: HashMap::new(),
            ret_ty: RType::Unit,
            try_depth: 0,
            loop_depth: 0,
            is_expr_tail: false,
            async_ctx: false,
        }
    }

    fn new(params: &[Param], ret_ty: RType) -> Self {
        let mut locals = HashMap::new();
        for p in params {
            let pty = match p.mode {
                ParamMode::Mut if RType::from_type_ann(&p.ty, true) == RType::StrView => {
                    RType::StringOwned
                }
                _ => RType::from_type_ann(&p.ty, true),
            };
            locals.insert(p.name.name.clone(), pty);
        }
        Self {
            locals,
            mutated_vars: HashSet::new(),
            remaining: HashMap::new(),
            ret_ty,
            try_depth: 0,
            loop_depth: 0,
            is_expr_tail: false,
            async_ctx: false,
        }
    }

    fn analyze_block(&mut self, block: &Block, globals: &HashMap<String, GlobalInfo>) {
        self.remaining.clear();
        self.mutated_vars.clear();
        collect_block_reads_and_muts(block, globals, &mut self.remaining, &mut self.mutated_vars);
    }

    fn consume_use(&mut self, name: &str) {
        if let Some(cnt) = self.remaining.get_mut(name) {
            *cnt = cnt.saturating_sub(1);
        }
    }

    fn remaining_uses(&self, name: &str) -> usize {
        self.remaining.get(name).copied().unwrap_or(0)
    }
}

fn collect_block_reads_and_muts(
    block: &Block,
    globals: &HashMap<String, GlobalInfo>,
    reads: &mut HashMap<String, usize>,
    mutated: &mut HashSet<String>,
) {
    for stmt in &block.stmts {
        match stmt {
            Stmt::ExprStmt { value, .. } | Stmt::Return { value, .. } => {
                collect_expr_reads_and_muts(value, globals, reads, mutated);
            }
            Stmt::Let { value, .. } | Stmt::LetDestruct { value, .. } => {
                collect_expr_reads_and_muts(value, globals, reads, mutated);
            }
            Stmt::Assign { target, value, .. } => {
                mutated.insert(target.base.name.clone());
                collect_expr_reads_and_muts(value, globals, reads, mutated);
            }
            Stmt::IndexAssign(ia) => {
                mutated.insert(ia.base.name.clone());
                *reads.entry(ia.base.name.clone()).or_insert(0) += 1;
                collect_expr_reads_and_muts(&ia.index, globals, reads, mutated);
                collect_expr_reads_and_muts(&ia.value, globals, reads, mutated);
            }
            Stmt::PlaceAssign(pa) => {
                mutated.insert(pa.base.name.clone());
                *reads.entry(pa.base.name.clone()).or_insert(0) += 1;
                for step in &pa.steps {
                    if let PlaceStep::Index(idx) = step {
                        collect_expr_reads_and_muts(idx, globals, reads, mutated);
                    }
                }
                collect_expr_reads_and_muts(&pa.value, globals, reads, mutated);
            }
            Stmt::If { cond, then, els, .. } => {
                collect_expr_reads_and_muts(cond, globals, reads, mutated);
                collect_block_reads_and_muts(then, globals, reads, mutated);
                if let Some(e) = els {
                    collect_block_reads_and_muts(e, globals, reads, mutated);
                }
            }
            Stmt::While { cond, body, .. } => {
                collect_expr_reads_and_muts(cond, globals, reads, mutated);
                collect_block_reads_and_muts(body, globals, reads, mutated);
            }
            Stmt::Loop { body, .. } | Stmt::Hold { body, .. } => {
                collect_block_reads_and_muts(body, globals, reads, mutated);
            }
            Stmt::ForIn { iter, body, .. } => {
                collect_expr_reads_and_muts(iter, globals, reads, mutated);
                collect_block_reads_and_muts(body, globals, reads, mutated);
            }
            Stmt::Try {
                body,
                catch,
                finally,
                ..
            } => {
                collect_block_reads_and_muts(body, globals, reads, mutated);
                if let Some(c) = catch {
                    collect_block_reads_and_muts(&c.body, globals, reads, mutated);
                }
                if let Some(f) = finally {
                    collect_block_reads_and_muts(f, globals, reads, mutated);
                }
            }
            _ => {}
        }
    }
}

fn collect_expr_reads_and_muts(
    expr: &Expr,
    globals: &HashMap<String, GlobalInfo>,
    reads: &mut HashMap<String, usize>,
    mutated: &mut HashSet<String>,
) {
    match &expr.kind {
        ExprKind::Var(id) => {
            // A parameter or block-local may shadow a global. Count uses
            // conservatively here. Only emission knows the lexical binding.
            *reads.entry(id.name.clone()).or_insert(0) += 1;
        }
        ExprKind::Binary { lhs, rhs, .. } => {
            collect_expr_reads_and_muts(lhs, globals, reads, mutated);
            collect_expr_reads_and_muts(rhs, globals, reads, mutated);
        }
        ExprKind::Unary { operand, .. }
        | ExprKind::Await(operand)
        | ExprKind::Go(operand)
        | ExprKind::TextDisplay(operand) => {
            collect_expr_reads_and_muts(operand, globals, reads, mutated);
        }
        ExprKind::Call { args, .. } | ExprKind::ConstCall { args, .. } => {
            for a in args {
                collect_expr_reads_and_muts(arg_expr(a), globals, reads, mutated);
            }
        }
        ExprKind::Method { recv, name, args } | ExprKind::MethodCall { recv, name, args, .. } => {
            if matches!(
                name.name.as_str(),
                "push" | "set" | "pop" | "insert" | "remove" | "clear" | "retain" | "exec"
            ) {
                if let ExprKind::Var(id) = &recv.kind {
                    mutated.insert(id.name.clone());
                }
            }
            // Mutation also needs a live receiver after a by-value call.
            collect_expr_reads_and_muts(recv, globals, reads, mutated);
            for a in args {
                collect_expr_reads_and_muts(arg_expr(a), globals, reads, mutated);
            }
        }
        ExprKind::CtorNamed { fields, .. } => {
            for f in fields {
                collect_expr_reads_and_muts(&f.value, globals, reads, mutated);
            }
        }
        ExprKind::ArrayLit(elems) | ExprKind::TupleLit(elems) => {
            for e in elems {
                collect_expr_reads_and_muts(e, globals, reads, mutated);
            }
        }
        ExprKind::Index { base, index } => {
            collect_expr_reads_and_muts(base, globals, reads, mutated);
            collect_expr_reads_and_muts(index, globals, reads, mutated);
        }
        ExprKind::Field { base, .. } => {
            collect_expr_reads_and_muts(base, globals, reads, mutated);
        }
        ExprKind::If {
            cond,
            then,
            else_chain,
            els,
            ..
        } => {
            collect_expr_reads_and_muts(cond, globals, reads, mutated);
            collect_expr_reads_and_muts(then, globals, reads, mutated);
            for (c, b) in else_chain {
                collect_expr_reads_and_muts(c, globals, reads, mutated);
                collect_expr_reads_and_muts(b, globals, reads, mutated);
            }
            if let Some(e) = els {
                collect_expr_reads_and_muts(e, globals, reads, mutated);
            }
        }
        _ => {}
    }
}

fn block_has_return(block: &Block) -> bool {
    block_has_matching_return(block, |_| true)
}

fn is_bare_return(expr: &Expr) -> bool {
    matches!(&expr.kind, ExprKind::TupleLit(items) if items.is_empty())
}

fn block_has_matching_return(block: &Block, predicate: fn(&Expr) -> bool) -> bool {
    block.stmts.iter().any(|s| match s {
        Stmt::Return { value, .. } => predicate(value),
        Stmt::If { then, els, .. } => {
            block_has_matching_return(then, predicate)
                || els.as_ref().is_some_and(|body| block_has_matching_return(body, predicate))
        }
        Stmt::While { body, .. } | Stmt::Loop { body, .. } | Stmt::ForIn { body, .. } => {
            block_has_matching_return(body, predicate)
        }
        Stmt::Try {
            body,
            catch,
            finally,
            ..
        } => {
            block_has_matching_return(body, predicate)
                || catch.as_ref().is_some_and(|c| block_has_matching_return(&c.body, predicate))
                || finally.as_ref().is_some_and(|body| block_has_matching_return(body, predicate))
        }
        _ => false,
    })
}

fn arg_expr(arg: &Arg) -> &Expr {
    match arg {
        Arg::Pos(e) | Arg::MovePos(e) | Arg::Named { value: e, .. } => e,
    }
}

fn global_rust_ident(name: &str) -> String {
    name.to_ascii_uppercase()
}

fn escape_rust_ident(name: &str) -> String {
    match name {
        "type" | "match" | "mod" | "fn" | "let" | "mut" | "pub" | "ref" | "use" | "loop"
        | "in" | "as" | "if" | "else" | "while" | "for" | "return" | "break" | "continue"
        | "struct" | "enum" | "impl" | "trait" | "const" | "static" | "async" | "await"
        | "move" | "dyn" | "where" => format!("r#{}", name),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_backend_borrows_regex_inputs_and_preserves_file_byte_types() {
        let source = r#"
pub fn filtered(text str, pattern str) str {
    var pat str = pattern
    let hit = Regex.test(text, pat)
    if hit {
        return Regex.replace(text, pat, "new", "g")
    }
    return text
}
pub fn duplicate(src str, dst str) int {
    var data list = File.read_bytes(src)
    return File.write_bytes(dst, data)
}
pub fn transfer(src str, dst str) int {
    let payload = fs.read_bytes(src)
    return fs.write_bytes(dst, payload)
}
"#;
        let code = emit_web_module(source, &WebLibOptions::default()).unwrap().rust_code;
        for expected in [
            "hit: bool = a2r_std::re::test(",
            "a2r_std::re::replace(",
            "data: Vec<i64> = a2r_std::fs::read_int_bytes(",
            "payload: Vec<i64> = a2r_std::fs::read_int_bytes(",
        ] {
            assert!(code.contains(expected), "{code}");
        }
        assert_eq!(code.matches("a2r_std::fs::write_int_bytes(").count(), 2);
    }

    #[test]
    fn accepts_legacy_auto_text_result_with_keyword_safe_json_field() {
        let source = r#"
pub fn task_action(task_id str, action str) str {
    let fields = "\"task_id\":\"" + task_id + "\""
    if action == "open_dir" {
        let result = json.parse("{}")
        let completed_task = result["task"]
        let target str = completed_task.managed_target
        if target == "" { return fields }
        return target
    }
    return fields
}
"#;
        let code = emit_web_module(source, &WebLibOptions::default())
            .expect("Auto text result and keyword-safe JSON access emit")
            .rust_code;
        assert!(code.contains("fn task_action("), "{code}");
    }

    #[test]
    fn emits_list_values_and_short_lived_global_guards() {
        let source = r#"
var ids List<int> = []
pub fn update(i int) str {
    ids.push(i)
    ids.set(i, ids.clone().get(i))
    ids.set(i, ids.get(i) + 1)
    return ids.get(i).str()
}
"#;
        let code = emit_web_module(source, &WebLibOptions::default()).unwrap().rust_code;
        assert!(code.contains("IDS.lock().unwrap()[index]; value"), "{code}");
        assert!(code.contains("&mut (IDS.lock().unwrap())[..]"), "{code}");
        assert!(code.contains(").to_string()"), "{code}");
        assert!(code.contains("=> list[idx] = val"));
        assert!(code.contains("let value = IDS.lock().unwrap().clone(); value"), "{code}");
        assert!(!code.contains(".get(") && !code.contains(".set("));
    }

    #[test]
    fn owns_string_elements_and_keeps_native_imports_distinct_from_stdlib() {
        let source = r#"
use auto.bridge: read_name
use auto.json: JsonValue
pub fn read(xs List<str>, i int) str {
    var out List<str> = []
    out.push(xs.get(i))
    out.set(0, read_name())
    return out.get(0)
}
"#;
        let code = emit_web_module(source, &WebLibOptions::default()).unwrap().rust_code;
        assert!(code.contains("use crate::bridge::read_name;"), "{code}");
        assert!(!code.contains("crate::json"));
        assert!(code.contains("(xs)[(i) as usize].clone()"), "{code}");
        assert!(code.contains("&mut (out)[..]"), "{code}");
    }

    #[test]
    fn list_set_marks_parameters_and_preserves_owned_elements_and_lexical_scope() {
        let source = r#"
var count int = 5
pub fn upd(xs List<int>) int {
    xs.set(0, 42)
    if true {
        let count int = 8
    }
    return count
}
pub fn inferred() str {
    var items = ["甲"]
    return items.get(0)
}
"#;
        let code = emit_web_module(source, &WebLibOptions::default()).unwrap().rust_code;
        assert!(code.contains("mut xs: Vec<i64>"), "{code}");
        assert!(code.contains("let value = COUNT.lock().unwrap().clone()"), "{code}");
        assert!(code.contains("甲\".to_string()"), "{code}");
        assert!(code.contains("(items)[(0) as usize].clone()"), "{code}");
    }

    #[test]
    fn list_mutation_keeps_receiver_alive_after_by_value_call() {
        let source = r#"
var ys List<int> = []
fn first(xs List<int>) int {
    return xs.get(0)
}
pub fn reuse(xs List<int>) int {
    let n int = first(xs)
    xs.set(0, n + 1)
    return n
}
pub fn hide(ys List<int>) int {
    let n int = first(ys)
    ys.set(0, n + 1)
    return ys.get(0)
}
"#;
        let code = emit_web_module(source, &WebLibOptions::default()).unwrap().rust_code;
        for name in ["xs", "ys"] {
            assert!(code.contains(&format!("first({name}.clone())")), "{code}");
            assert!(code.contains(&format!("&mut ({name})[..]")), "{code}");
        }
        assert!(!code.contains("YS.lock()"), "{code}");
    }

    #[test]
    fn emits_global_literal_increment_with_one_lock() {
        let source = r#"
var nextid int = 4

pub fn advance() {
    nextid = nextid + 1
}
"#;
        let emitted = emit_web_module(source, &WebLibOptions::default()).expect("emit increment");
        assert!(
            emitted.rust_code.contains("*NEXTID.lock().unwrap() += 1;"),
            "{}",
            emitted.rust_code
        );
        assert_eq!(emitted.rust_code.matches("NEXTID.lock()").count(), 1);
    }

    #[test]
    fn emits_works_record_alias_and_stdlib_calls() {
        let src = r#"
pub type Work = { work_id: str, title: str, revision: int }

pub fn new_work_id() str {
    let now int = time.now_sec()
    let n int = now * 1000
    return n.to_string()
}

pub fn make_work(work_id str, title str) Work {
    return Work { work_id: work_id, title: title, revision: 0 }
}
"#;
        let out = emit_web_module(
            src,
            &WebLibOptions {
                module_name: "works".to_string(),
                ..Default::default()
            },
        )
        .expect("emit works");
        assert!(out.rust_code.contains("pub struct Work"), "{}", out.rust_code);
        assert!(out.rust_code.contains("pub revision: i64"), "{}", out.rust_code);
        assert!(
            out.rust_code.contains("a2r_std::time::now_sec()"),
            "{}",
            out.rust_code
        );
        assert!(
            out.rust_code.contains("work_id: work_id.to_string()"),
            "{}",
            out.rust_code
        );
        assert!(
            out.stdlib_refs
                .iter()
                .any(|r| r.module == "time" && r.symbol == "now_sec"),
            "{:?}",
            out.stdlib_refs
        );
    }

    #[test]
    fn emits_dynamic_json_try_catch_and_list_reuse_clone() {
        let src = r#"
use auto.json: JsonValue
fn inspect(value JsonValue) str {
    var parsed = null
    parsed = json.parse("{}")
    try {
        if value.active { return "active" }
        try { if parsed.nested != null { return "nested" } } catch {}
    } catch {}
    return "after"
}
fn sum(xs List<int>) int { return xs[0] }
fn reuse() int {
    var values = List<int>.new([7])
    let first int = sum(values)
    return first + sum(values)
}
"#;
        let out = emit_web_module(
            src,
            &WebLibOptions {
                module_name: "probe".to_string(),
                ..Default::default()
            },
        )
        .expect("emit probe");
        assert!(
            out.rust_code.contains("json_condition"),
            "{}",
            out.rust_code
        );
        assert!(
            out.rust_code.contains("return Some(__v)"),
            "{}",
            out.rust_code
        );
        assert!(
            out.rust_code.contains("sum(values.clone())"),
            "{}",
            out.rust_code
        );
        assert!(
            out.rust_code.contains("serde_json::Value::Null"),
            "{}",
            out.rust_code
        );
    }

    #[test]
    fn rejects_undefined_call_with_module_and_symbol() {
        let src = r#"fn check(x) bool { return unknown_helper(x) == "int" }"#;
        let err = emit_web_module(
            src,
            &WebLibOptions {
                module_name: "library".to_string(),
                ..Default::default()
            },
        )
        .unwrap_err();
        assert!(err.contains("library.at"), "{err}");
        assert!(err.contains("undefined function: unknown_helper"), "{err}");
    }

    #[test]
    fn emits_store_sqlite_env_fs_and_empty_list() {
        let src = r#"
use api: Contact
var contacts List<Contact> = List<Contact>.new([])
var nextid int = 0
pub fn init_store() int {
    fs.mkdir_all(Env.get("DATA_ROOT"))
    var db SqliteDb = sqlite.open(Env.get("DB_PATH"))
    db.exec("SELECT 1")
    var rows List<List<str>> = db.query("SELECT 'a'")
    var empty List<Contact> = []
    return empty.len() as int
}
"#;
        let _ = src;
        let src2 = r#"
use api: Contact
var contacts List<Contact> = List<Contact>.new([])
pub fn init_store(sender str) int {
    fs.mkdir_all(Env.get("DATA_ROOT"))
    var db SqliteDb = sqlite.open(Env.get("DB_PATH"))
    db.exec("SELECT 1")
    var rows List<List<str>> = db.query("SELECT 'a'")
    var empty List<Contact> = []
    return rows.len()
}
"#;
        let out = emit_web_module(
            src2,
            &WebLibOptions {
                module_name: "store".to_string(),
                ..Default::default()
            },
        )
        .expect("emit store");
        assert!(out.rust_code.contains("use crate::api::Contact;"), "{}", out.rust_code);
        assert!(out.rust_code.contains("a2r_std::fs::mkdir_all"), "{}", out.rust_code);
        assert!(out.rust_code.contains("a2r_std::env::get"), "{}", out.rust_code);
        assert!(out.rust_code.contains("a2r_std::sqlite::open"), "{}", out.rust_code);
    }

    #[test]
    fn emits_handler_body_lines_with_async() {
        let (lines, _) = emit_handler_body(
            "return db.records(seed)",
            &WebLibOptions {
                module_name: "api_handler".to_string(),
                async_ctx: false,
                known_types: vec![(
                    "Entry".to_string(),
                    vec![("value".to_string(), "str".to_string())],
                )],
                known_params: vec![("seed".to_string(), "str".to_string())],
                ..Default::default()
            },
        )
        .expect("emit handler body");
        assert!(
            lines.iter().any(|l| l.contains("crate::db::records") || l.contains("db.records")),
            "{:?}",
            lines
        );
    }

    #[test]
    fn emits_bare_crate_image_use_and_upload_await() {
        let img_src = r#"
use auto.image

pub fn open_session(root str) str {
    return image.open_session(root)
}
"#;
        let out = emit_web_module(
            img_src,
            &WebLibOptions {
                module_name: "image_service".to_string(),
                ..Default::default()
            },
        )
        .expect("emit image_service");
        assert!(out.rust_code.contains("use crate::image;"), "{}", out.rust_code);
        assert!(out.rust_code.contains("image::open_session(root)"), "{}", out.rust_code);

        let (lines, refs) = emit_handler_body(
            r#"
let root = env.get("UPLOADS_ROOT")
let staging = env.get("UPLOADS_STAGING")
let session = http.upload_receive(req, root, staging, "{\"mode\":\"raw\"}")
let meta = http.upload_metadata(session)
return http.upload_commit(session, "a.bin")
"#,
            &WebLibOptions {
                module_name: "api_handler".to_string(),
                async_ctx: true,
                known_params: vec![("req".to_string(), "UploadRequest".to_string())],
                ..Default::default()
            },
        )
        .expect("emit upload handler");
        let joined = lines.join("\n");
        assert!(joined.contains("upload_receive(req, root, staging"), "{joined}");
        assert!(joined.contains(").await;"), "{joined}");
        assert!(joined.contains("upload_metadata(&session)"), "{joined}");
        assert!(
            refs.iter().any(|r| r.symbol == "upload_receive" && r.emitted.ends_with(".await")),
            "{refs:?}"
        );
    }
}
