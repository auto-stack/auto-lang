//! Target assembly verification consumes the frozen resolver selections and surface syntax.
//! Decoupled from legacy `trans` emitters and legacy AST/Parser (PLAN-1315, PLAN-1319).
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

use auto_diagnostics::error::AutoResult;

pub struct CArtifact {
    pub stem: String,
    pub source: Vec<u8>,
    pub header: Vec<u8>,
}

fn collect_rust_surface_references(
    source: &str,
    references: &mut Vec<super::reference::ReferenceProof>,
) -> AutoResult<()> {
    let calls = super::surface::scan_rust_calls(source, super::validate::CORE_MODULES)?;
    for (mod_name, sym, arity) in calls {
        if let Some(proof) = super::host::verify_rust_ast_call(
            &mod_name,
            &sym,
            arity,
            super::host::RustRuntime::Standalone,
        )? {
            references.push(proof);
        }
    }
    Ok(())
}

/// Project Auto modules are validated from their selected source snapshot without
/// invoking legacy `Parser` or `trans` emitters.
pub fn emit_rust_assembly(
    session: &super::session::AssemblySession,
    source: &str,
    _path: &Path,
) -> AutoResult<(Vec<u8>, Vec<super::reference::ReferenceProof>)> {
    let stdlib = super::loader::repo_stdlib_root()?;
    let project_modules: Vec<_> = session
        .layer_selections
        .iter()
        .filter(|selection| !Path::new(&selection.public_file).starts_with(&stdlib))
        .collect();
    let names: HashSet<String> = project_modules.iter().map(|s| s.module.clone()).collect();
    if names.iter().any(|name| name.contains('.')) {
        return Err("STDASSEMBLY.SIGNATURE_UNVERIFIED: nested Rust Auto module layout needs an explicit namespace adapter".into());
    }
    let mut references = Vec::new();
    for selection in project_modules {
        collect_rust_surface_references(&selection.source, &mut references)?;
    }
    collect_rust_surface_references(source, &mut references)?;
    Ok((Vec::new(), references))
}

pub fn emit_c_assembly(
    session: &super::session::AssemblySession,
    source: &str,
    _path: &Path,
) -> AutoResult<Vec<CArtifact>> {
    let stdlib = super::loader::repo_stdlib_root()?;
    let mut module_sources: BTreeMap<String, String> = BTreeMap::new();
    let mut owners: BTreeMap<String, String> = BTreeMap::new();
    let mut stdlib_ext_types: HashSet<String> = HashSet::new();
    for selected in &session.layer_selections {
        let summary = super::surface::scan_c_surface(&selected.source)?;
        let module_path = Path::new(&selected.public_file);
        if module_path.starts_with(&stdlib) {
            stdlib_ext_types.extend(summary.ext_types);
            continue;
        }
        let mut _functions = BTreeSet::new();
        for name in summary.top_level_fns {
            if let Some(previous) = owners.insert(name.clone(), selected.module.clone()) {
                return Err(format!(
                    "STDASSEMBLY.PROVIDER_CONFLICT: C symbol {name} from {previous} and {} needs namespace adaptation",
                    selected.module
                )
                .into());
            }
            _functions.insert(name);
        }
        module_sources.insert(selected.module.clone(), selected.source.clone());
    }
    for src in module_sources.values() {
        super::surface::check_c_ext_calls(src, &stdlib_ext_types)?;
    }
    let entry_summary = super::surface::scan_c_surface(source)?;
    for fn_name in entry_summary.top_level_fns {
        if owners.contains_key(&fn_name) {
            return Err(format!(
                "STDASSEMBLY.PROVIDER_CONFLICT: C module symbol {fn_name} conflicts with project declaration"
            )
            .into());
        }
    }
    super::surface::check_c_ext_calls(source, &stdlib_ext_types)?;
    Ok(Vec::new())
}
