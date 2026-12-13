//! PLAN-1350: checked Web function bindings (`use.web <fn>[, <fn>] from "<path>"`).
//!
//! An AGE package module may import local functions from a Web port. The
//! import itself only records local names and the written path
//! ([`super::ast::UseWebItem`]); the host (AutoUI) owns source-file
//! resolution and supplies one [`AgeWebBinding`] per (module, path, name):
//!
//! - [`AgeWebResolution::Local`] — a synchronous Auto function in another
//!   module of the same closure. It is checked like an ordinary import.
//! - [`AgeWebResolution::Host`] — a Web (ES module) export. The host declares
//!   the signature; the checker types every call site against it and the
//!   checked JS widget target emits the call. No other target admits it.
//!
//! Without a host scope every `use.web` import is a named rejection
//! (`source.use-web.target`), so ordinary modules and the other targets keep
//! their existing behaviour.

use std::cell::RefCell;
use std::collections::BTreeMap;

use crate::atom_text::{Diagnostic, Span, Stage};
use crate::runtime_contract::sha256_hex;

use super::resolve::VT;

/// Symbol family of a synchronous host-resolved Web call
/// (`auto.web.call.v1/<identity>`): the call returns its value directly.
pub const WEB_CALL_PREFIX: &str = "auto.web.call.v1/";
/// Symbol family of an asynchronous host-resolved Web call
/// (`auto.web.await.v1/<identity>`): the export returns a Promise, the
/// source `.wait`s the call, and the call suspends its caller.
pub const WEB_AWAIT_PREFIX: &str = "auto.web.await.v1/";

/// One value crossing a Web call. A closed set: text, boolean, integer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AgeWebType {
    Str,
    Bool,
    Int,
}

impl AgeWebType {
    /// The Auto spelling the host declares it with.
    pub fn name(self) -> &'static str {
        match self {
            AgeWebType::Str => "str",
            AgeWebType::Bool => "bool",
            AgeWebType::Int => "int",
        }
    }

    /// Parse the Auto spelling (`str`/`Str`/`bool`/`int`).
    pub fn parse(word: &str) -> Option<AgeWebType> {
        match word {
            "str" | "Str" => Some(AgeWebType::Str),
            "bool" => Some(AgeWebType::Bool),
            "int" => Some(AgeWebType::Int),
            _ => None,
        }
    }

    /// The argument type a call site must supply.
    pub fn param_vt(self) -> VT {
        match self {
            AgeWebType::Str => VT::Str,
            AgeWebType::Bool => VT::Bool,
            AgeWebType::Int => VT::I32,
        }
    }

    /// The result type a call site yields (owned text, like the HTTP lane).
    pub fn result_vt(self) -> VT {
        match self {
            AgeWebType::Str => VT::StrOwned,
            other => other.param_vt(),
        }
    }
}

/// A Web (ES module) export the host resolved for one imported name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgeWebHostFn {
    /// ES module the host will import (identified by the host, e.g. its
    /// project-relative source path).
    pub export_module: String,
    /// The export name inside that module.
    pub export_name: String,
    /// Parameters in call order: (written name, type).
    pub params: Vec<(String, AgeWebType)>,
    pub result: AgeWebType,
    /// `true` when the export returns a Promise: the call must be `.wait`ed
    /// and suspends the calling handler.
    pub asynchronous: bool,
}

/// How the host resolved one `use.web` name.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AgeWebResolution {
    /// A function of another module in this closure (`<package>::<id>`).
    Local { module: String },
    /// A Web export with the declared signature.
    Host(AgeWebHostFn),
    /// The host found the export but cannot declare its signature.
    Unresolved { reason: String },
}

/// One host binding: (importing module, written path, imported name).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgeWebBinding {
    /// Importing unit key (`<package>::<id>`).
    pub module: String,
    /// The path exactly as written in the import.
    pub path: String,
    pub name: String,
    pub resolution: AgeWebResolution,
}

/// Host-supplied Web bindings for one package compilation.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AgeWebImports {
    pub bindings: Vec<AgeWebBinding>,
}

impl AgeWebImports {
    /// Stable content identity of the bindings (sorted, length-prefixed).
    pub fn digest(&self) -> String {
        let mut rows: Vec<String> = self.bindings.iter().map(binding_row).collect();
        rows.sort();
        let mut text = String::from("auto.web.imports.v1\n");
        for row in rows {
            text.push_str(&row.len().to_string());
            text.push(':');
            text.push_str(&row);
            text.push('\n');
        }
        sha256_hex(text.as_bytes())
    }
}

fn binding_row(binding: &AgeWebBinding) -> String {
    let resolution = match &binding.resolution {
        AgeWebResolution::Local { module } => format!("local:{module}"),
        AgeWebResolution::Host(host) => format!("host:{}", host_signature_text(host)),
        AgeWebResolution::Unresolved { reason } => format!("unresolved:{reason}"),
    };
    format!(
        "{}\u{1}{}\u{1}{}\u{1}{}",
        binding.module, binding.path, binding.name, resolution
    )
}

/// (export module, export name, params, result, asynchronous) — the part of
/// a host binding that fixes the call symbol and the checked signature.
fn host_signature_text(host: &AgeWebHostFn) -> String {
    let params = host
        .params
        .iter()
        .map(|(name, ty)| format!("{name}:{}", ty.name()))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "{}\u{1}{}\u{1}{}\u{1}{}\u{1}{}",
        host.export_module,
        host.export_name,
        params,
        host.result.name(),
        host.asynchronous
    )
}

/// The call symbol of a host binding: stable in (export module, export
/// name, signature), so two imports of the same export share one def and a
/// changed signature gets a new one. An asynchronous export takes the
/// `await` family: the symbol alone tells a consumer that the call suspends.
pub fn web_call_symbol(host: &AgeWebHostFn) -> String {
    let prefix = if host.asynchronous {
        WEB_AWAIT_PREFIX
    } else {
        WEB_CALL_PREFIX
    };
    format!(
        "{prefix}{}",
        &sha256_hex(host_signature_text(host).as_bytes())[..16]
    )
}

/// Whether `symbol` names a host-resolved Web call (either family).
pub fn is_web_symbol(symbol: &str) -> bool {
    symbol.starts_with(WEB_CALL_PREFIX) || symbol.starts_with(WEB_AWAIT_PREFIX)
}

/// Whether `symbol` is an asynchronous Web call (it suspends its caller).
pub fn web_symbol_is_async(symbol: &str) -> bool {
    symbol.starts_with(WEB_AWAIT_PREFIX)
}

/// A host-resolved Web function as the binder hands it to resolution.
#[derive(Clone, Debug)]
pub(crate) struct WebHostSig {
    /// Mangled owner symbol (the name the merged program calls).
    pub owner: String,
    /// Importing unit key.
    pub module: String,
    /// Written local name (diagnostics).
    pub local: String,
    /// Written import path (facts for the consumer).
    pub path: String,
    pub host: AgeWebHostFn,
    pub symbol: &'static str,
    pub span: Span,
}

thread_local! {
    static WEB_SCOPE: RefCell<Option<WebScope>> = const { RefCell::new(None) };
    static INTERNED: RefCell<BTreeMap<String, &'static str>> = const { RefCell::new(BTreeMap::new()) };
}

#[derive(Default)]
struct WebScope {
    imports: Option<AgeWebImports>,
    hosts: BTreeMap<String, WebHostSig>,
}

/// Run `f` with the host's Web bindings in scope (the package lane). Nested
/// scopes restore the outer one. The restore is a drop guard: a panic inside
/// `f` that the host catches must not leave this thread's next compilation
/// authorized by a stale host scope.
pub fn with_web_imports<T>(imports: &AgeWebImports, f: impl FnOnce() -> T) -> T {
    struct Restore(Option<WebScope>);
    impl Drop for Restore {
        fn drop(&mut self) {
            WEB_SCOPE.with(|scope| scope.replace(self.0.take()));
        }
    }
    let _restore = Restore(WEB_SCOPE.with(|scope| {
        scope.replace(Some(WebScope {
            imports: Some(imports.clone()),
            hosts: BTreeMap::new(),
        }))
    }));
    f()
}

/// Whether a host scope is active at all.
pub(crate) fn scope_active() -> bool {
    WEB_SCOPE.with(|scope| scope.borrow().is_some())
}

/// The binding for one (module, path, name), when the host supplied it.
pub(crate) fn scope_binding(module: &str, path: &str, name: &str) -> Option<AgeWebBinding> {
    WEB_SCOPE.with(|scope| {
        let scope = scope.borrow();
        let imports = scope.as_ref()?.imports.as_ref()?;
        imports
            .bindings
            .iter()
            .rev()
            .find(|b| b.module == module && b.path == path && b.name == name)
            .cloned()
    })
}

/// Register the host functions the binder resolved (resolution reads them).
pub(crate) fn set_scope_hosts(hosts: Vec<WebHostSig>) {
    WEB_SCOPE.with(|scope| {
        if let Some(scope) = scope.borrow_mut().as_mut() {
            scope.hosts = hosts.into_iter().map(|h| (h.owner.clone(), h)).collect();
        }
    });
}

/// The host function a merged-program callee name addresses, if any.
pub(crate) fn scope_host_by_owner(owner: &str) -> Option<WebHostSig> {
    WEB_SCOPE.with(|scope| {
        scope
            .borrow()
            .as_ref()
            .and_then(|scope| scope.hosts.get(owner).cloned())
    })
}

/// Every host function of the current scope, in symbol order.
pub(crate) fn scope_host_facts() -> Vec<WebHostSig> {
    WEB_SCOPE.with(|scope| {
        scope
            .borrow()
            .as_ref()
            .map(|scope| scope.hosts.values().cloned().collect())
            .unwrap_or_default()
    })
}

/// The checked signature of a Web call symbol: (params, result payload).
pub(crate) fn signature(symbol: &str) -> Option<(Vec<VT>, VT)> {
    if !is_web_symbol(symbol) {
        return None;
    }
    let scope = WEB_SCOPE.with(|scope| scope.borrow().as_ref().map(|s| s.hosts.clone()))?;
    let host = scope.values().find(|h| h.symbol == symbol)?;
    Some((
        host.host
            .params
            .iter()
            .map(|(_, ty)| ty.param_vt())
            .collect(),
        host.host.result.result_vt(),
    ))
}

/// Intern a call symbol for the process lifetime (HIR intrinsic symbols are
/// `&'static str`; one entry per distinct binding identity).
pub(crate) fn intern_symbol(symbol: &str) -> &'static str {
    INTERNED.with(|table| {
        let mut table = table.borrow_mut();
        if let Some(hit) = table.get(symbol).copied() {
            return hit;
        }
        let leaked: &'static str = Box::leak(symbol.to_string().into_boxed_str());
        table.insert(symbol.to_string(), leaked);
        leaked
    })
}

pub(crate) fn named_rejection(
    code: &'static str,
    message: impl Into<String>,
    span: Span,
) -> Diagnostic {
    Diagnostic::new(Stage::Bind, code, message.into(), span)
}

/// One Web export the checked package calls: what the JS widget consumer
/// needs to generate the ES import and bind the call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgeWebCallFact {
    /// The intrinsic symbol the emitted JS calls (`auto.web.call.v1/<id>`).
    pub symbol: String,
    /// Importing unit key.
    pub module: String,
    /// Written local name at the import.
    pub local: String,
    /// The import path exactly as written.
    pub path: String,
    pub host: AgeWebHostFn,
}

/// Content identity of the host bindings in scope (`None`: no host scope).
pub(crate) fn scope_digest() -> Option<String> {
    WEB_SCOPE.with(|scope| {
        scope
            .borrow()
            .as_ref()
            .and_then(|scope| scope.imports.as_ref().map(AgeWebImports::digest))
    })
}

/// The Web exports of the current scope, in symbol order.
pub(crate) fn scope_call_facts() -> Vec<AgeWebCallFact> {
    scope_host_facts()
        .into_iter()
        .map(|host| AgeWebCallFact {
            symbol: host.symbol.to_string(),
            module: host.module,
            local: host.local,
            path: host.path,
            host: host.host,
        })
        .collect()
}

/// What the binder must add for the Web imports of one package.
#[derive(Default)]
pub(crate) struct WebPlan {
    /// Per importing unit: ordinary imports standing in for `Local` names.
    pub local_imports: BTreeMap<String, Vec<super::packages::PackageImport>>,
    /// Per importing unit: (bound name, merged-program callee symbol).
    pub binds: BTreeMap<String, Vec<(String, String)>>,
    pub hosts: Vec<WebHostSig>,
}

fn reject<T>(
    key: &str,
    code: &'static str,
    message: String,
    span: Span,
) -> Result<T, (String, Diagnostic)> {
    Err((key.to_string(), named_rejection(code, message, span)))
}

/// Resolve every `use.web` import of the closure against the host scope.
/// Returns the package diagnostic of the first rejected import.
pub(crate) fn plan_web_imports(
    units: &BTreeMap<String, super::packages::PackageSyntax>,
    entry: &str,
    age_face: bool,
) -> Result<WebPlan, (String, Diagnostic)> {
    let mut plan = WebPlan::default();
    for (key, unit) in units {
        if unit.web_imports.is_empty() {
            continue;
        }
        let (package, module) = key.split_once("::").unwrap_or((key, ""));
        if !age_face || !scope_active() {
            let import = &unit.web_imports[0];
            return reject(
                key,
                "source.use-web.target",
                format!(
                    "`use.web {} from \"{}\"` is admitted only on the checked Web component target with host-resolved bindings; this compilation supplies none",
                    import.syms[0].name, import.path
                ),
                import.span,
            );
        }
        let mut seen: BTreeMap<String, String> = BTreeMap::new();
        for import in &unit.web_imports {
            let bad_path =
                import.path.is_empty() || import.path.chars().any(|c| c == '"' || c.is_control());
            if bad_path {
                return reject(
                    key,
                    "source.use-web.syntax",
                    "a Web import path must be a non-empty string literal without quotes or control characters".to_string(),
                    import.path_span,
                );
            }
            for sym in &import.syms {
                if let Some(path) = seen.get(&sym.name) {
                    let (code, message) = if *path == import.path {
                        (
                            "source.use-web.duplicate",
                            format!("Web import `{}` from `{path}` is declared twice", sym.name),
                        )
                    } else {
                        (
                            "source.use-web.conflict",
                            format!(
                                "Web import `{}` is bound from both `{path}` and `{}`; one name takes one source",
                                sym.name, import.path
                            ),
                        )
                    };
                    return reject(key, code, message, sym.span);
                }
                if unit.declarations.contains_key(&sym.name)
                    || unit.imports.iter().any(|i| i.bound_name() == sym.name)
                {
                    return reject(
                        key,
                        "source.use-web.duplicate",
                        format!(
                            "Web import `{}` conflicts with a declaration or import of the same name in this module",
                            sym.name
                        ),
                        sym.span,
                    );
                }
                seen.insert(sym.name.clone(), import.path.clone());
                let Some(binding) = scope_binding(key, &import.path, &sym.name) else {
                    return reject(
                        key,
                        "source.use-web.unbound",
                        format!(
                            "Web import `{}` from `{}` has no host binding for module `{key}`",
                            sym.name, import.path
                        ),
                        sym.span,
                    );
                };
                match binding.resolution {
                    AgeWebResolution::Local { module: target_id } => {
                        let target_key = super::packages::unit_key(package, &target_id);
                        let Some(target) = units.get(&target_key) else {
                            return reject(
                                key,
                                "source.use-web.module",
                                format!(
                                    "Web import `{}` from `{}` is bound to local module `{target_key}`, which is not part of this package closure",
                                    sym.name, import.path
                                ),
                                sym.span,
                            );
                        };
                        let declared = target.program.items.iter().any(|item| {
                            matches!(item, super::ast::Item::Fn(f) if f.name.name == sym.name)
                        });
                        if !declared || !target.exports.contains(&sym.name) {
                            return reject(
                                key,
                                "source.use-web.export",
                                format!(
                                    "local module `{target_key}` has no public function for Web import `{}` from `{}`",
                                    sym.name, import.path
                                ),
                                sym.span,
                            );
                        }
                        plan.local_imports.entry(key.clone()).or_default().push(
                            super::packages::PackageImport {
                                path: vec![target_id, sym.name.clone()],
                                alias: None,
                                reexport: false,
                                span: sym.span,
                            },
                        );
                    }
                    AgeWebResolution::Host(host) => {
                        let owner = super::packages::fn_symbol(package, module, &sym.name, entry);
                        let symbol = intern_symbol(&web_call_symbol(&host));
                        plan.binds
                            .entry(key.clone())
                            .or_default()
                            .push((sym.name.clone(), owner.clone()));
                        plan.hosts.push(WebHostSig {
                            owner,
                            module: key.clone(),
                            local: sym.name.clone(),
                            path: import.path.clone(),
                            host,
                            symbol,
                            span: sym.span,
                        });
                    }
                    AgeWebResolution::Unresolved { reason } => {
                        return reject(
                            key,
                            "source.use-web.signature",
                            format!(
                                "Web import `{}` from `{}` has no usable signature: {reason}",
                                sym.name, import.path
                            ),
                            sym.span,
                        );
                    }
                }
            }
        }
    }
    Ok(plan)
}
