//! PLAN-1477 (M6 B4): Reusable Layer F (`semantic_frontend`) and Layer T
//! (`semantic_tree`) invocation adapter extracted from PLAN-1464
//! `m5-semantic-modules`.
//!
//! Strict admission invariants:
//! * Every assembled profile MUST first be reopened strictly from disk via
//!   `m4_profiles::reopen_assembled_profile`, validating all 9 closure files
//!   and `manifest.json` against the locked expectation and explicitly
//!   rejecting handwritten `aac/semantics/semantic_frontend.at`.
//! * Layer F loads ONLY the 7 modules (`FRONTEND_CLOSURE_MODULES`) with ZERO
//!   external `std.*` dependencies; drivers may import only `app.paged` and
//!   `app.semantic_frontend`.
//! * Layer T adds `semantic_tree.at` (8 modules: `TREE_CLOSURE_MODULES`) with
//!   explicit `std.bytes` and `std.text` (`TREE_STD_DEPS`); drivers may import
//!   only `app.paged` and `app.semantic_tree`.
//! * Any unapproved directory, wrong profile, missing module, hidden symbol,
//!   reverse import, or missing stdlib for T is refused BEFORE entering any
//!   query service, with ZERO fallback to handwritten frontend.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;
use std::time::Instant;

use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::ExecLimits;
use ace_core::runtime_contract::sha256_hex;
use ace_core::source::adapter::RUNTIME_TEXT_CAPABILITY;
use ace_core::source::packages::{
    bind_packages_auto, unit_key, BoundPackages, PackageModuleInput, PACKAGES_CAPABILITY,
};
use ace_source_query::modules::packages::{
    assemble_auto_package_stdlib_inputs, compile_package_product_auto, PackageProduct,
};
use ace_source_query::service::{
    FrontendCallFact, FrontendFunctionFact, FrontendIdentityBinding, FrontendSourceFacts,
    ServiceByteSpan, ServiceDiagnosticItem,
};

use crate::m4_profiles::{
    reopen_assembled_profile, ValidatedBundle, AACE_FRONTEND_FILES, ASSEMBLED_CLOSURE_FILES,
    ASSEMBLED_MANIFEST_FILE,
};
use crate::BUDGET;

pub const FRONTEND_CLOSURE_MODULES: [&str; 7] = [
    "paged.at",
    "aace_frontend_rt.at",
    "aace_gen_kinds.at",
    "aace_gen_lexer.at",
    "aace_gen_parser.at",
    "aace_gen_ast.at",
    "semantic_frontend.at",
];

pub const TREE_CLOSURE_MODULES: [&str; 8] = [
    "paged.at",
    "aace_frontend_rt.at",
    "aace_gen_kinds.at",
    "aace_gen_lexer.at",
    "aace_gen_parser.at",
    "aace_gen_ast.at",
    "semantic_frontend.at",
    "semantic_tree.at",
];

pub const TREE_STD_DEPS: [&str; 2] = ["bytes", "text"];

pub const CANONICAL_PAGED: &str = include_str!("../../../aac/support/paged.at");
pub const CANONICAL_GENERATED_FRONTEND: &str = include_str!("../aace_generated_frontend.at");
pub const CANONICAL_HANDWRITTEN_FRONTEND: &str =
    include_str!("../../../aac/semantics/semantic_frontend.at");
pub const CANONICAL_SEMANTIC_TREE: &str = include_str!("../../../aac/semantics/semantic_tree.at");

#[derive(Debug, Clone)]
pub struct FileAudit {
    pub name: String,
    pub origin: &'static str,
    pub bytes: usize,
    pub sha256: String,
}

#[derive(Debug, Clone)]
pub struct ApprovedClosure {
    pub config: String,
    pub bundle: ValidatedBundle,
    pub files: BTreeMap<String, String>,
    pub audit: Vec<FileAudit>,
}

impl ApprovedClosure {
    /// Build a strict `FrontendIdentityBinding` for Layer `"F"` or `"T"` from
    /// this approved 9-module closure.
    pub fn frontend_identity(&self, layer: &str) -> Result<FrontendIdentityBinding, String> {
        let binding = FrontendIdentityBinding {
            config: self.config.clone(),
            profile: self.bundle.profile.clone(),
            layer: layer.to_string(),
            frontend_id: "generated-auto-av".to_string(),
            grammar_name: self.bundle.grammar_name.clone(),
            grammar_id: self.bundle.grammar_id.clone(),
            source_hash: self.bundle.source_hash.clone(),
            domain_map_hash: self.bundle.domain_map_hash.clone(),
            modules_digest: self.bundle.modules_digest.clone(),
            contract_version: self.bundle.contract_version,
            codec_version: self.bundle.codec_version,
        };
        binding.validate()?;
        Ok(binding)
    }
}

#[derive(Debug, Clone)]
pub struct LayerGraphSummary {
    pub layer: String,
    pub app_units: Vec<String>,
    pub std_units: Vec<String>,
    pub module_import_edges: BTreeMap<String, Vec<String>>,
    pub direct_call_edges: Vec<String>,
    pub reachable_symbols: Vec<String>,
}

/// One parsed AST row returned by real Layer F or Layer T.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ObservedAstRow {
    pub index: usize,
    pub parent: i64,
    pub role: String,
    pub kind: String,
    pub start: usize,
    pub end: usize,
    pub first_child: Option<i64>,
    pub next_sibling: Option<i64>,
}

/// One labeled source's observation returned by Layer F or Layer T.
#[derive(Debug, Clone)]
pub struct ObservedSourceCase {
    pub label: String,
    pub rc: i64,
    pub rows: Vec<ObservedAstRow>,
    pub facts: FrontendSourceFacts,
}

/// Batch observation output produced by a single real Layer F or Layer T
/// invocation on an approved 9-module profile.
#[derive(Debug, Clone)]
pub struct LayerObservationBatch {
    pub layer: String,
    pub config: String,
    pub frontend_identity: FrontendIdentityBinding,
    pub graph: LayerGraphSummary,
    pub cases: BTreeMap<String, ObservedSourceCase>,
}

pub fn run_on_big_stack<T: Send + 'static, F: FnOnce() -> Result<T, String> + Send + 'static>(
    name: &str,
    f: F,
) -> Result<T, String> {
    let handle = std::thread::Builder::new()
        .name(name.to_string())
        .stack_size(32 * 1024 * 1024)
        .spawn(f)
        .map_err(|e| format!("spawn {name}: {e}"))?;
    match handle.join() {
        Ok(res) => res,
        Err(_) => Err(format!("thread `{name}` panicked")),
    }
}

pub fn auto_str_lit(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Strictly reopen an assembled directory via `m4_profiles::reopen_assembled_profile`,
/// then audit every module's exact name, source origin, byte size, and SHA-256.
/// Explicitly refuses handwritten `aac/semantics/semantic_frontend.at`.
pub fn approve_assembled_profile(config: &str, dir: &Path) -> Result<ApprovedClosure, String> {
    let (bundle, closure) = reopen_assembled_profile(config, dir)
        .map_err(|e| format!("strict reopen `{config}` at {} failed: {e}", dir.display()))?;

    if closure.len() != ASSEMBLED_CLOSURE_FILES.len() {
        return Err(format!(
            "approved closure for `{config}` has {} files, expected {}",
            closure.len(),
            ASSEMBLED_CLOSURE_FILES.len()
        ));
    }

    let manifest_raw = std::fs::read_to_string(dir.join(ASSEMBLED_MANIFEST_FILE))
        .map_err(|e| format!("read manifest.json: {e}"))?;

    let bundle_gen_map: BTreeMap<&str, &str> = bundle
        .files
        .iter()
        .map(|(n, s)| (n.as_str(), s.as_str()))
        .collect();

    let mut files = BTreeMap::new();
    let mut audit = Vec::with_capacity(closure.len());
    let paged_sha = sha256_hex(CANONICAL_PAGED.as_bytes());
    let gen_fe_sha = sha256_hex(CANONICAL_GENERATED_FRONTEND.as_bytes());
    let hw_fe_sha = sha256_hex(CANONICAL_HANDWRITTEN_FRONTEND.as_bytes());
    let tree_sha = sha256_hex(CANONICAL_SEMANTIC_TREE.as_bytes());

    if gen_fe_sha == hw_fe_sha {
        return Err(
            "internal invariant failure: generated and handwritten semantic_frontend.at share SHA-256"
                .into(),
        );
    }

    for (expected_name, (actual_name, src)) in ASSEMBLED_CLOSURE_FILES.iter().zip(closure.iter()) {
        if actual_name != expected_name {
            return Err(format!(
                "closure module order/name mismatch: got `{actual_name}`, expected `{expected_name}`"
            ));
        }
        let actual_sha = sha256_hex(src.as_bytes());
        let origin = if *expected_name == "paged.at" {
            if actual_sha != paged_sha {
                return Err(format!(
                    "paged.at SHA-256 {actual_sha} != canonical aac/support/paged.at {paged_sha}"
                ));
            }
            "aac/support/paged.at"
        } else if AACE_FRONTEND_FILES.contains(expected_name) {
            let expected_src = bundle_gen_map.get(expected_name).copied().ok_or_else(|| {
                format!("validated bundle missing generated entry `{expected_name}`")
            })?;
            let exp_sha = sha256_hex(expected_src.as_bytes());
            if exp_sha != actual_sha || expected_src.len() != src.len() {
                return Err(format!(
                    "generated module `{expected_name}` disagrees with validated bundle: actual ({}, {actual_sha}) != expected ({}, {exp_sha})",
                    src.len(),
                    expected_src.len()
                ));
            }
            let needle_name = format!("\"name\": \"{expected_name}\"");
            let needle_bytes = format!("\"bytes\": {}", src.len());
            let needle_sha = format!("\"sha256\": \"{actual_sha}\"");
            if !manifest_raw.contains(&needle_name)
                || !manifest_raw.contains(&needle_bytes)
                || !manifest_raw.contains(&needle_sha)
            {
                return Err(format!(
                    "manifest.json does not record validated generated entry `{expected_name}` ({} bytes, {actual_sha})",
                    src.len()
                ));
            }
            "generated-5-locked"
        } else if *expected_name == "profile_identity.at" {
            if !src.contains(&bundle.grammar_id) || !src.contains(&bundle.modules_digest) {
                return Err(
                    "profile_identity.at does not carry validated grammar_id/modules_digest".into(),
                );
            }
            "assembly-stamped-identity"
        } else if *expected_name == "semantic_frontend.at" {
            if actual_sha == hw_fe_sha {
                return Err(
                    "semantic_frontend.at matches handwritten aac/semantics/semantic_frontend.at; refused"
                        .into(),
                );
            }
            if actual_sha != gen_fe_sha {
                return Err(format!(
                    "semantic_frontend.at SHA-256 {actual_sha} != canonical tests/aac-syntax/aace_generated_frontend.at {gen_fe_sha}"
                ));
            }
            "tests/aac-syntax/aace_generated_frontend.at"
        } else if *expected_name == "semantic_tree.at" {
            if actual_sha != tree_sha {
                return Err(format!(
                    "semantic_tree.at SHA-256 {actual_sha} != canonical aac/semantics/semantic_tree.at {tree_sha}"
                ));
            }
            "aac/semantics/semantic_tree.at"
        } else {
            return Err(format!("unexpected closure module `{expected_name}`"));
        };

        audit.push(FileAudit {
            name: actual_name.clone(),
            origin,
            bytes: src.len(),
            sha256: actual_sha,
        });
        files.insert(actual_name.clone(), src.clone());
    }

    Ok(ApprovedClosure {
        config: config.to_string(),
        bundle,
        files,
        audit,
    })
}

/// Select an explicit module list strictly by name from an already-approved
/// in-memory closure. Refuses unknown, duplicate, or missing names.
pub fn select_modules_in_memory(
    approved: &ApprovedClosure,
    names: &[&str],
) -> Result<Vec<(String, String)>, String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::with_capacity(names.len());
    for &name in names {
        if !seen.insert(name) {
            return Err(format!("duplicate module selection `{name}`"));
        }
        let src = approved.files.get(name).ok_or_else(|| {
            format!(
                "approved closure `{}` missing requested module `{name}`",
                approved.config
            )
        })?;
        out.push((name.to_string(), src.clone()));
    }
    Ok(out)
}

/// Explicitly select ONLY the requested `std.*` modules (no wildcard loading),
/// returning `(std_inputs, needs_in_capability)`.
pub fn select_explicit_std_inputs(
    std_ids: &[&str],
) -> Result<(Vec<PackageModuleInput>, bool), String> {
    if std_ids.is_empty() {
        return Ok((Vec::new(), false));
    }
    let synthetic_probe: Vec<(String, String)> = std_ids
        .iter()
        .map(|id| (format!("probe_{id}.at"), format!("use std.{id}._\n")))
        .collect();
    let (raw_std, needs_in) = assemble_auto_package_stdlib_inputs(&synthetic_probe);
    let mut by_id: BTreeMap<String, PackageModuleInput> = BTreeMap::new();
    for inp in raw_std {
        by_id.insert(inp.id.clone(), inp);
    }
    let mut out = Vec::with_capacity(std_ids.len());
    for &id in std_ids {
        let inp = by_id.remove(id).ok_or_else(|| {
            format!("explicit std module `std.{id}` not found in stdlib assembly")
        })?;
        out.push(inp);
    }
    Ok((out, needs_in))
}

pub fn build_package_inputs(
    app_files: &[(String, String)],
    driver_src: &str,
    std_inputs: Vec<PackageModuleInput>,
) -> Result<Vec<PackageModuleInput>, String> {
    let mut inputs = std_inputs;
    let mut seen_app = BTreeSet::new();
    for (name, src) in app_files {
        let stem = name
            .strip_suffix(".at")
            .ok_or_else(|| format!("app module `{name}` does not end with `.at`"))?;
        if stem == "main" {
            return Err("closure must not contain `main.at` (driver lives outside closure)".into());
        }
        if !seen_app.insert(stem.to_string()) {
            return Err(format!("duplicate app module `{stem}`"));
        }
        inputs.push(PackageModuleInput {
            package: "app".to_string(),
            version: "0.1.0".to_string(),
            id: stem.to_string(),
            source: src.clone(),
            provider: None,
        });
    }
    inputs.push(PackageModuleInput {
        package: "app".to_string(),
        version: "0.1.0".to_string(),
        id: "main".to_string(),
        source: driver_src.to_string(),
        provider: None,
    });
    Ok(inputs)
}

pub fn default_caps(needs_in: bool) -> Vec<String> {
    let mut caps = vec![
        PACKAGES_CAPABILITY.to_string(),
        RUNTIME_TEXT_CAPABILITY.to_string(),
    ];
    if needs_in {
        caps.push(ace_core::source::packages::IN_CAPABILITY.to_string());
    }
    caps
}

/// Independent comment/string-aware scanner for `use <pkg>.<mod>.<item>` edges
/// so we never rely solely on binder metadata to detect reverse imports.
fn scan_use_targets(source: &str) -> Vec<(usize, String, String)> {
    let mut cleaned = String::with_capacity(source.len());
    let bytes = source.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'/' {
            while i < bytes.len() && bytes[i] != b'\n' {
                cleaned.push(' ');
                i += 1;
            }
        } else if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
            cleaned.push_str("  ");
            i += 2;
            while i + 1 < bytes.len() && !(bytes[i] == b'*' && bytes[i + 1] == b'/') {
                cleaned.push(if bytes[i] == b'\n' { '\n' } else { ' ' });
                i += 1;
            }
            if i + 1 < bytes.len() {
                cleaned.push_str("  ");
                i += 2;
            }
        } else if bytes[i] == b'"' {
            cleaned.push('"');
            i += 1;
            while i < bytes.len() && bytes[i] != b'"' {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    cleaned.push_str("  ");
                    i += 2;
                } else {
                    cleaned.push(if bytes[i] == b'\n' { '\n' } else { ' ' });
                    i += 1;
                }
            }
            if i < bytes.len() {
                cleaned.push('"');
                i += 1;
            }
        } else {
            cleaned.push(bytes[i] as char);
            i += 1;
        }
    }
    let mut out = Vec::new();
    for (idx, line) in cleaned.lines().enumerate() {
        let trimmed = line.trim();
        let rest = trimmed
            .strip_prefix("pub use ")
            .or_else(|| trimmed.strip_prefix("use "));
        let Some(rest) = rest else { continue };
        let path_part = rest.split_whitespace().next().unwrap_or("");
        let parts: Vec<&str> = path_part.split('.').collect();
        if parts.len() >= 3 {
            let target_unit = format!("{}::{}", parts[0], parts[1]);
            out.push((idx + 1, target_unit, parts[2].to_string()));
        }
    }
    out
}

/// Check the unidirectional boundary invariant directly on source files before
/// or alongside binding: `semantic_frontend.at` must NEVER import
/// `app::semantic_tree` or `app::profile_identity`, and F modules must NEVER
/// import `std::*`.
pub fn check_layer_direction_rules(
    layer: &str,
    app_files: &[(String, String)],
    allow_std: &[&str],
) -> Result<(), (String, String, String)> {
    let allowed_std_units: BTreeSet<String> =
        allow_std.iter().map(|s| format!("std::{s}")).collect();
    for (name, src) in app_files {
        let stem = name.strip_suffix(".at").unwrap_or(name);
        let caller = format!("app::{stem}");
        for (line_no, target_unit, item) in scan_use_targets(src) {
            if stem == "semantic_frontend" && target_unit == "app::semantic_tree" {
                return Err((
                    caller,
                    format!("app::semantic_tree::{item}"),
                    format!(
                        "reverse dependency violation in `{layer}` at {name}:{line_no}: `app::semantic_frontend` must not import `app::semantic_tree.{item}`"
                    ),
                ));
            }
            if stem != "main" && target_unit == "app::profile_identity" {
                return Err((
                    caller,
                    format!("app::profile_identity::{item}"),
                    format!(
                        "identity isolation violation in `{layer}` at {name}:{line_no}: closure module `{name}` must not import `app::profile_identity.{item}`"
                    ),
                ));
            }
            if target_unit.starts_with("std::") && !allowed_std_units.contains(&target_unit) {
                return Err((
                    caller,
                    format!("{target_unit}::{item}"),
                    format!(
                        "disallowed external std import in `{layer}` at {name}:{line_no}: `{name}` imports `{target_unit}.{item}` (allowed: {allowed_std_units:?})"
                    ),
                ));
            }
        }
    }
    Ok(())
}

pub fn summarize_bound_graph(layer: &str, bound: &BoundPackages) -> LayerGraphSummary {
    let mut app_units = Vec::new();
    let mut std_units = Vec::new();
    let mut module_import_edges: BTreeMap<String, Vec<String>> = BTreeMap::new();

    for (key, syntax) in &bound.units {
        if key.starts_with("app::") {
            app_units.push(key.clone());
        } else {
            std_units.push(key.clone());
        }
        let mut targets = BTreeSet::new();
        for imp in &syntax.imports {
            if imp.path.len() >= 2 {
                targets.insert(format!("{}::{}", imp.path[0], imp.path[1]));
            }
        }
        module_import_edges.insert(key.clone(), targets.into_iter().collect());
    }
    app_units.sort();
    std_units.sort();

    let mut call_pairs = BTreeSet::new();
    for (from_sym, to_syms) in &bound.references {
        if let Some((fp, fm, _)) = bound.origins.get(from_sym) {
            let from_u = unit_key(fp, fm);
            for to_sym in to_syms {
                if let Some((tp, tm, _)) = bound.origins.get(to_sym) {
                    let to_u = unit_key(tp, tm);
                    if from_u != to_u {
                        call_pairs.insert(format!("{from_u} -> {to_u}"));
                    }
                }
            }
        }
    }

    let mut reachable = BTreeSet::new();
    let mut queue: Vec<String> = bound
        .origins
        .iter()
        .filter(|(_, (p, m, f))| p == "app" && m == "main" && f == "main")
        .map(|(sym, _)| sym.clone())
        .collect();
    while let Some(sym) = queue.pop() {
        if !reachable.insert(sym.clone()) {
            continue;
        }
        if let Some(nexts) = bound.references.get(&sym) {
            for next in nexts {
                if !reachable.contains(next) {
                    queue.push(next.clone());
                }
            }
        }
    }
    let mut reachable_symbols: Vec<String> = reachable
        .iter()
        .filter_map(|sym| {
            bound
                .origins
                .get(sym)
                .map(|(p, m, f)| format!("{p}::{m}::{f}"))
        })
        .collect();
    reachable_symbols.sort();
    reachable_symbols.dedup();

    LayerGraphSummary {
        layer: layer.to_string(),
        app_units,
        std_units,
        module_import_edges,
        direct_call_edges: call_pairs.into_iter().collect(),
        reachable_symbols,
    }
}

pub fn assert_frontend_graph(graph: &LayerGraphSummary) -> Result<(), String> {
    let expected_app: Vec<String> = {
        let mut v: Vec<String> = FRONTEND_CLOSURE_MODULES
            .iter()
            .map(|f| format!("app::{}", f.trim_end_matches(".at")))
            .collect();
        v.push("app::main".to_string());
        v.sort();
        v
    };
    if graph.app_units != expected_app {
        return Err(format!(
            "Layer F app units mismatch: got {:?}, expected {:?}",
            graph.app_units, expected_app
        ));
    }
    if !graph.std_units.is_empty() {
        return Err(format!(
            "Layer F must have 0 external std units, got {:?}",
            graph.std_units
        ));
    }
    if graph.app_units.iter().any(|u| u == "app::semantic_tree") {
        return Err("Layer F unexpectedly contains app::semantic_tree".into());
    }
    if graph.app_units.iter().any(|u| u == "app::profile_identity") {
        return Err("Layer F unexpectedly contains app::profile_identity".into());
    }
    let main_imports = graph
        .module_import_edges
        .get("app::main")
        .cloned()
        .unwrap_or_default();
    if main_imports
        != vec![
            "app::paged".to_string(),
            "app::semantic_frontend".to_string(),
        ]
    {
        return Err(format!(
            "Layer F driver must import only app::paged and app::semantic_frontend, got {:?}",
            main_imports
        ));
    }
    Ok(())
}

pub fn assert_tree_graph(graph: &LayerGraphSummary) -> Result<(), String> {
    let expected_app: Vec<String> = {
        let mut v: Vec<String> = TREE_CLOSURE_MODULES
            .iter()
            .map(|f| format!("app::{}", f.trim_end_matches(".at")))
            .collect();
        v.push("app::main".to_string());
        v.sort();
        v
    };
    if graph.app_units != expected_app {
        return Err(format!(
            "Layer T app units mismatch: got {:?}, expected {:?}",
            graph.app_units, expected_app
        ));
    }
    let expected_std = vec!["std::bytes".to_string(), "std::text".to_string()];
    if graph.std_units != expected_std {
        return Err(format!(
            "Layer T std units mismatch: got {:?}, expected {:?}",
            graph.std_units, expected_std
        ));
    }
    if graph.app_units.iter().any(|u| u == "app::profile_identity") {
        return Err("Layer T unexpectedly contains app::profile_identity".into());
    }
    let main_imports = graph
        .module_import_edges
        .get("app::main")
        .cloned()
        .unwrap_or_default();
    if main_imports != vec!["app::paged".to_string(), "app::semantic_tree".to_string()] {
        return Err(format!(
            "Layer T driver must import only app::paged and app::semantic_tree, got {:?}",
            main_imports
        ));
    }
    let fe_imports = graph
        .module_import_edges
        .get("app::semantic_frontend")
        .cloned()
        .unwrap_or_default();
    if fe_imports.iter().any(|t| t == "app::semantic_tree") {
        return Err("Layer T violation: semantic_frontend imports semantic_tree".into());
    }
    let tree_imports = graph
        .module_import_edges
        .get("app::semantic_tree")
        .cloned()
        .unwrap_or_default();
    for req in [
        "app::paged",
        "app::semantic_frontend",
        "std::bytes",
        "std::text",
    ] {
        if !tree_imports.iter().any(|t| t == req) {
            return Err(format!(
                "Layer T semantic_tree missing expected import `{req}` in {:?}",
                tree_imports
            ));
        }
    }
    Ok(())
}

fn retain_entry_closure(mir: &mut ace_av_core::mir::MirModule) -> Result<(), String> {
    use ace_av_core::mir::{CalleeRef, MirInstr};
    let mut retained = vec![false; mir.funcs.len()];
    let mut pending = mir.init.clone();
    pending.push(mir.entry);
    while let Some(index) = pending.pop() {
        let selected = retained.get_mut(index as usize).ok_or("function index")?;
        if *selected {
            continue;
        }
        *selected = true;
        pending.extend(
            mir.funcs[index as usize]
                .blocks
                .iter()
                .flat_map(|b| &b.instrs)
                .filter_map(|i| match i {
                    MirInstr::Call {
                        callee: CalleeRef::Func(t),
                        ..
                    }
                    | MirInstr::CreateClosure {
                        callee: CalleeRef::Func(t),
                        ..
                    } => Some(*t),
                    _ => None,
                }),
        );
    }
    let mut next = 0u32;
    let mapping: Vec<Option<u32>> = retained
        .iter()
        .map(|&keep| {
            keep.then(|| {
                let index = next;
                next += 1;
                Some(index)
            })
            .flatten()
        })
        .collect();
    let mut it = retained.into_iter();
    mir.funcs.retain(|_| it.next().unwrap_or(false));
    let remap = |i: &mut u32| -> Result<(), String> {
        *i = mapping
            .get(*i as usize)
            .copied()
            .flatten()
            .ok_or("callee outside closure")?;
        Ok(())
    };
    remap(&mut mir.entry)?;
    for i in &mut mir.init {
        remap(i)?;
    }
    for ins in mir
        .funcs
        .iter_mut()
        .flat_map(|f| &mut f.blocks)
        .flat_map(|b| &mut b.instrs)
    {
        if let MirInstr::Call {
            callee: CalleeRef::Func(t),
            ..
        }
        | MirInstr::CreateClosure {
            callee: CalleeRef::Func(t),
            ..
        } = ins
        {
            remap(t)?;
        }
    }
    Ok(())
}

fn exec_package_product_in_memory(tag: &str, product: &PackageProduct) -> Result<String, String> {
    let t_low = Instant::now();
    let init_names: Vec<String> = product
        .bound
        .module_init_order
        .iter()
        .filter_map(|k| product.bound.module_init_fns.get(k).cloned())
        .collect();
    let entry = "d_main";
    let mut mir = ace_lowering::lower_checked_ac_auto_package_with_init(
        &product.compiled.checked,
        entry,
        1,
        &init_names,
    )
    .map_err(|e| format!("lower {tag}: {e:?}"))?;
    if !mir
        .capabilities
        .iter()
        .any(|c| c == RUNTIME_TEXT_CAPABILITY)
    {
        mir.capabilities.push(RUNTIME_TEXT_CAPABILITY.to_string());
    }
    retain_entry_closure(&mut mir).map_err(|e| format!("prune {tag}: {e}"))?;
    let low_s = t_low.elapsed().as_secs_f64();
    let t_abc = Instant::now();
    let units = ace_av::cache::split_units(&mir).map_err(|e| format!("split {tag}: {e}"))?;
    let mut codes = Vec::with_capacity(units.len());
    for unit in units {
        let verified =
            ace_av_core::verify_mir(&unit).map_err(|e| format!("verify_mir {tag}: {e:?}"))?;
        let abc = ace_av_core::encode_abc(verified.module())
            .map_err(|e| format!("encode_abc {tag}: {e:?}"))?;
        let decoded = ace_av_core::decode_abc(&abc.to_flat())
            .map_err(|e| format!("decode_abc {tag}: {e:?}"))?;
        let loaded = ace_av_core::verify_abc(decoded, &verified.module().owner)
            .map_err(|e| format!("verify_abc {tag}: {e:?}"))?;
        codes.push(std::sync::Arc::new(
            ace_av_core::function_code::FunctionCode::admit_unit(loaded, 1)
                .map_err(|e| format!("admit_unit {tag}: {e:?}"))?,
        ));
    }
    let snap = ace_av_core::program_snapshot::ProgramSnapshot::link(codes, entry, 1)
        .map_err(|e| format!("link {tag}: {e:?}"))?;
    let abc_s = t_abc.elapsed().as_secs_f64();
    let t_av = Instant::now();
    let limits = ExecLimits {
        max_steps: 2_000_000_000,
        wall: std::time::Duration::from_secs(60),
        ..ExecLimits::default()
    };
    let (out, _trace) =
        ace_av_core::execute_program(&snap, &limits, &ace_av_core::CancelFlag::default());
    let av_s = t_av.elapsed().as_secs_f64();
    if std::env::var_os("M5_TIMING_TRACE").is_some() {
        eprintln!("[timing] {tag}: lower={low_s:.3}s abc_link={abc_s:.3}s av_exec={av_s:.3}s");
    }
    match out {
        ExecOutcome::Success {
            value: Value::Str(h),
            ..
        } => String::from_utf8(h.bytes().to_vec()).map_err(|e| format!("utf8 {tag}: {e}")),
        other => Err(format!("av run {tag}: {other:?}")),
    }
}

pub fn bind_compile_and_exec(
    tag: &str,
    layer: &str,
    app_files: &[(String, String)],
    driver_src: &str,
    std_ids: &[&str],
) -> Result<(LayerGraphSummary, String), String> {
    check_layer_direction_rules(layer, app_files, std_ids).map_err(|(_, _, msg)| msg)?;
    let (std_inputs, needs_in) = select_explicit_std_inputs(std_ids)?;
    let inputs = build_package_inputs(app_files, driver_src, std_inputs)?;
    let caps = default_caps(needs_in);

    let t_comp = Instant::now();
    let product =
        compile_package_product_auto(&inputs, "app::main", &caps, BUDGET).map_err(|ds| {
            format!(
                "{tag} compile rejected in {}: {} {} @{}..{}",
                ds[0].module,
                ds[0].diagnostic.code,
                ds[0].diagnostic.message,
                ds[0].diagnostic.span.start,
                ds[0].diagnostic.span.end
            )
        })?;
    let comp_s = t_comp.elapsed().as_secs_f64();
    if std::env::var_os("M5_TIMING_TRACE").is_some() {
        eprintln!("[timing] {tag}: compile_bind={comp_s:.3}s");
    }
    let graph = summarize_bound_graph(layer, &product.bound);
    let output = exec_package_product_in_memory(tag, &product)?;
    Ok((graph, output))
}

/// Bind-only preflight check (runs direction rules + `bind_packages_auto`,
/// used for fast negative controls before entering query).
pub fn bind_layer_checked(
    layer: &str,
    app_files: &[(String, String)],
    driver_src: &str,
    std_ids: &[&str],
) -> Result<LayerGraphSummary, String> {
    check_layer_direction_rules(layer, app_files, std_ids).map_err(|(_, _, msg)| msg)?;
    let (std_inputs, needs_in) = select_explicit_std_inputs(std_ids)?;
    let inputs = build_package_inputs(app_files, driver_src, std_inputs)?;
    let caps = default_caps(needs_in);
    let bound = bind_packages_auto(&inputs, "app::main", &caps, BUDGET).map_err(|d| {
        format!(
            "{}: {} {}",
            d.module, d.diagnostic.code, d.diagnostic.message
        )
    })?;
    Ok(summarize_bound_graph(layer, &bound))
}

// ---------------------------------------------------------------------------
// PLAN-1477: Reusable Layer F and Layer T structured source observation
// ---------------------------------------------------------------------------

/// Render a minimal Layer F driver importing ONLY `app.paged` and
/// `app.semantic_frontend` (ZERO `std.*`, ZERO `semantic_tree`, ZERO
/// `profile_identity`) that parses every `(label, source)` in `sources`.
pub fn render_frontend_query_driver(sources: &[(&str, &str)]) -> String {
    let mut out = String::from(
        r#"use app.paged.paged_from_flat
use app.paged.paged_get
use app.paged.paged_len
use app.paged.paged_new
use app.semantic_frontend.frontend_ast_canonical
use app.semantic_frontend.frontend_ast_stride
use app.semantic_frontend.frontend_contract_version
use app.semantic_frontend.frontend_domain_map_hash
use app.semantic_frontend.frontend_grammar_name
use app.semantic_frontend.frontend_id
use app.semantic_frontend.frontend_join_rows
use app.semantic_frontend.frontend_n_rules
use app.semantic_frontend.frontend_parse_semantic_source
use app.semantic_frontend.frontend_render_diagnostics
use app.semantic_frontend.frontend_str_to_bytes

fn digit_str(d int) Str {
    if (d == 0) { return "0" }
    if (d == 1) { return "1" }
    if (d == 2) { return "2" }
    if (d == 3) { return "3" }
    if (d == 4) { return "4" }
    if (d == 5) { return "5" }
    if (d == 6) { return "6" }
    if (d == 7) { return "7" }
    if (d == 8) { return "8" }
    return "9"
}

fn int_to_str(n int) Str {
    if (n == 0) { return "0" }
    var neg = false
    var v = n
    if (v < 0) {
        neg = true
        v = 0 - v
    }
    var rev = List<int>.new()
    for (v > 0) {
        rev.push(v % 10)
        v = v / 10
    }
    var s = ""
    if (neg) { s = "-" }
    var i = rev.len() - 1
    for (i >= 0) {
        s = s + digit_str(rev.get(i))
        i = i - 1
    }
    return s
}

fn run_one(label Str, text Str, sid int, pg List<int>) Str {
    var out = List<Str>.new()
    let src = paged_from_flat(frontend_str_to_bytes(text))
    var rows = paged_new()
    var diag = paged_new()
    var firsts = paged_new()
    var nullable = paged_new()
    let rc = frontend_parse_semantic_source(pg, 0, src, sid, 1, rows, diag, firsts, nullable)
    let nrows = paged_len(rows) / frontend_ast_stride()
    let dlen = paged_len(diag)
    out.push("CASE " + label + " rc=" + int_to_str(rc) + " rows=" + int_to_str(nrows) + " diag_len=" + int_to_str(dlen) + "\n")
    if (nrows > 0) {
        out.push(frontend_ast_canonical(rows))
    }
    if (dlen >= 4) {
        out.push("DIAG0 "
            + int_to_str(paged_get(diag, 0)) + " "
            + int_to_str(paged_get(diag, 1)) + " "
            + int_to_str(paged_get(diag, 2)) + " "
            + int_to_str(paged_get(diag, 3)) + "\n")
        out.push("DIAGS_BEGIN\n")
        out.push(frontend_render_diagnostics(diag))
        out.push("DIAGS_END\n")
    }
    return frontend_join_rows(out, out.len())
}

fn main() Str {
    var pg = List<int>.new()
    var out = List<Str>.new()
    out.push("META id=" + frontend_id()
        + " cv=" + int_to_str(frontend_contract_version())
        + " grammar=" + frontend_grammar_name()
        + " domain_hash=" + frontend_domain_map_hash()
        + " rules=" + int_to_str(frontend_n_rules(pg)) + "\n")
"#,
    );
    for (idx, (label, src)) in sources.iter().enumerate() {
        writeln!(
            out,
            "    out.push(run_one({}, {}, {}, pg))",
            auto_str_lit(label),
            auto_str_lit(src),
            idx
        )
        .expect("write driver");
    }
    out.push_str("    return frontend_join_rows(out, out.len())\n}\n");
    out
}

/// Render a minimal Layer T driver importing ONLY `app.paged` and
/// `app.semantic_tree` (ZERO direct `semantic_frontend`, ZERO `profile_identity`,
/// ZERO direct `std.*` imports in driver) that parses every `(label, source)`
/// through `semantic_tree` and verifies `build_child_index` + `spelling`.
pub fn render_tree_query_driver(sources: &[(&str, &str)]) -> String {
    let mut out = String::from(
        r#"use app.paged.paged_get
use app.paged.paged_len
use app.paged.paged_new
use app.semantic_tree.active_frontend_contract
use app.semantic_tree.active_frontend_id
use app.semantic_tree.add_module_name
use app.semantic_tree.append_paged_slice
use app.semantic_tree.append_source
use app.semantic_tree.build_child_index
use app.semantic_tree.domain_map_hash
use app.semantic_tree.end_of
use app.semantic_tree.first_child
use app.semantic_tree.kind
use app.semantic_tree.n_rules
use app.semantic_tree.next_sibling
use app.semantic_tree.parent
use app.semantic_tree.parse_semantic_source
use app.semantic_tree.role
use app.semantic_tree.row_count
use app.semantic_tree.spelling
use app.semantic_tree.start_of

fn digit_str(d int) Str {
    if (d == 0) { return "0" }
    if (d == 1) { return "1" }
    if (d == 2) { return "2" }
    if (d == 3) { return "3" }
    if (d == 4) { return "4" }
    if (d == 5) { return "5" }
    if (d == 6) { return "6" }
    if (d == 7) { return "7" }
    if (d == 8) { return "8" }
    return "9"
}

fn int_to_str(n int) Str {
    if (n == 0) { return "0" }
    var neg = false
    var v = n
    if (v < 0) {
        neg = true
        v = 0 - v
    }
    var rev = List<int>.new()
    for (v > 0) {
        rev.push(v % 10)
        v = v / 10
    }
    var s = ""
    if (neg) { s = "-" }
    var i = rev.len() - 1
    for (i >= 0) {
        s = s + digit_str(rev.get(i))
        i = i - 1
    }
    return s
}

fn bool_str(b bool) Str {
    if (b) { return "true" }
    return "false"
}

fn join_lines(lines List<Str>) Str {
    var s = ""
    var i = 0
    for (i < lines.len()) {
        s = s + lines.get(i)
        i = i + 1
    }
    return s
}

fn host_bytes(s Str) List<List<int>> {
    var tmp = paged_new()
    let _a = add_module_name(tmp, s)
    let n = paged_get(tmp, 0)
    var out = paged_new()
    let _b = append_paged_slice(out, tmp, 1, 1 + n)
    return out
}

fn run_one(label Str, text Str, sid int, pg List<int>) Str {
    var out = List<Str>.new()
    let src = host_bytes(text)
    var rows = paged_new()
    var diag = paged_new()
    var firsts = paged_new()
    var nullable = paged_new()
    let rc = parse_semantic_source(pg, 0, src, sid, 1, rows, diag, firsts, nullable)
    var pbytes = paged_new()
    var past = paged_new()
    var bases = paged_new()
    var roots = paged_new()
    var links = paged_new()
    var idx_ok = false
    var nrows = 0
    if (rc >= 0) {
        if (append_source(src, rows, pbytes, past, bases, roots)) {
            idx_ok = build_child_index(past, links)
            nrows = row_count(past)
        }
    }
    let dlen = paged_len(diag)
    out.push("CASE " + label
        + " rc=" + int_to_str(rc)
        + " rows=" + int_to_str(nrows)
        + " diag_len=" + int_to_str(dlen)
        + " index=" + bool_str(idx_ok) + "\n")
    if (rc >= 0 && idx_ok) {
        var r = 0
        for (r < nrows) {
            var rname = role(pg, past, r)
            if (rname == "") { rname = "_" }
            let fc = first_child(links, r)
            let ns = next_sibling(links, r)
            let st = start_of(past, r)
            let en = end_of(past, r)
            if (fc < 0) {
                let sp = spelling(pbytes, past, r)
                out.push("ROW " + int_to_str(r)
                    + " p=" + int_to_str(parent(past, r))
                    + " span=" + int_to_str(st) + ".." + int_to_str(en)
                    + " kind=" + kind(pg, past, r)
                    + " role=" + rname
                    + " first=" + int_to_str(fc)
                    + " next=" + int_to_str(ns)
                    + " slen=" + int_to_str(sp.len())
                    + " leaf=<<" + sp + ">>\n")
            } else {
                out.push("ROW " + int_to_str(r)
                    + " p=" + int_to_str(parent(past, r))
                    + " span=" + int_to_str(st) + ".." + int_to_str(en)
                    + " kind=" + kind(pg, past, r)
                    + " role=" + rname
                    + " first=" + int_to_str(fc)
                    + " next=" + int_to_str(ns)
                    + " slen=" + int_to_str(en - st) + "\n")
            }
            r = r + 1
        }
    }
    if (dlen >= 4) {
        out.push("DIAG0 "
            + int_to_str(paged_get(diag, 0)) + " "
            + int_to_str(paged_get(diag, 1)) + " "
            + int_to_str(paged_get(diag, 2)) + " "
            + int_to_str(paged_get(diag, 3)) + "\n")
    }
    return join_lines(out)
}

fn main() Str {
    var pg = List<int>.new()
    var out = List<Str>.new()
    out.push("TMETA id=" + active_frontend_id()
        + " cv=" + int_to_str(active_frontend_contract())
        + " domain_hash=" + domain_map_hash()
        + " rules=" + int_to_str(n_rules(pg)) + "\n")
"#,
    );
    for (idx, (label, src)) in sources.iter().enumerate() {
        writeln!(
            out,
            "    out.push(run_one({}, {}, {}, pg))",
            auto_str_lit(label),
            auto_str_lit(src),
            idx
        )
        .expect("write tree driver");
    }
    out.push_str("    return join_lines(out)\n}\n");
    out
}

/// Strictly invoke Layer F (7 modules, 0 stdlib) on an already-approved
/// 9-module profile and return structured author-span & call-target facts.
pub fn observe_frontend_sources(
    approved: &ApprovedClosure,
    sources: &[(&str, &str)],
) -> Result<LayerObservationBatch, String> {
    let f_files = select_modules_in_memory(approved, &FRONTEND_CLOSURE_MODULES)?;
    let driver = render_frontend_query_driver(sources);
    let (graph, out) = bind_compile_and_exec(
        &format!("m6-f-{}", approved.config),
        "F",
        &f_files,
        &driver,
        &[],
    )?;
    assert_frontend_graph(&graph)?;
    parse_frontend_batch_output(approved, graph, sources, &out)
}

/// Strictly invoke Layer T (8 modules + explicit `std.bytes` and `std.text`)
/// on an already-approved 9-module profile and return structured author-span,
/// child-index, and call-target facts.
pub fn observe_tree_sources(
    approved: &ApprovedClosure,
    sources: &[(&str, &str)],
) -> Result<LayerObservationBatch, String> {
    let t_files = select_modules_in_memory(approved, &TREE_CLOSURE_MODULES)?;
    let driver = render_tree_query_driver(sources);
    let (graph, out) = bind_compile_and_exec(
        &format!("m6-t-{}", approved.config),
        "T",
        &t_files,
        &driver,
        &TREE_STD_DEPS,
    )?;
    assert_tree_graph(&graph)?;
    parse_tree_batch_output(approved, graph, sources, &out)
}

/// Convenience single-source Layer F invocation.
pub fn observe_frontend_source(
    approved: &ApprovedClosure,
    label: &str,
    source: &str,
) -> Result<ObservedSourceCase, String> {
    let mut batch = observe_frontend_sources(approved, &[(label, source)])?;
    batch
        .cases
        .remove(label)
        .ok_or_else(|| format!("Layer F batch missing `{label}`"))
}

/// Convenience single-source Layer T invocation.
pub fn observe_tree_source(
    approved: &ApprovedClosure,
    label: &str,
    source: &str,
) -> Result<ObservedSourceCase, String> {
    let mut batch = observe_tree_sources(approved, &[(label, source)])?;
    batch
        .cases
        .remove(label)
        .ok_or_else(|| format!("Layer T batch missing `{label}`"))
}

fn parse_frontend_batch_output(
    approved: &ApprovedClosure,
    graph: LayerGraphSummary,
    sources: &[(&str, &str)],
    out: &str,
) -> Result<LayerObservationBatch, String> {
    let src_map: BTreeMap<&str, &str> = sources.iter().copied().collect();
    let mut meta_checked = false;
    let mut cur_label: Option<String> = None;
    let mut mode = 0u8; // 0=none, 1=ast, 2=diags
    let mut raw_cases: BTreeMap<
        String,
        (
            i64,
            Vec<ObservedAstRow>,
            Option<(i64, usize, usize, i64)>,
            Vec<String>,
        ),
    > = BTreeMap::new();

    for line in out.lines() {
        if line.starts_with("META ") {
            for needle in [
                "id=generated-auto-av",
                &format!("cv={}", approved.bundle.contract_version),
                &format!("grammar={}", approved.bundle.grammar_name),
                &format!("domain_hash={}", approved.bundle.domain_map_hash),
            ] {
                if !line.contains(needle) {
                    return Err(format!(
                        "Layer F `{}` runtime META missing `{needle}` in `{line}`",
                        approved.config
                    ));
                }
            }
            meta_checked = true;
        } else if let Some(rest) = line.strip_prefix("CASE ") {
            mode = 0;
            let parts: Vec<&str> = rest.split_whitespace().collect();
            if parts.len() < 4 {
                return Err(format!("malformed F CASE line: {line}"));
            }
            let label = parts[0].to_string();
            let rc: i64 = parts[1]
                .strip_prefix("rc=")
                .ok_or("CASE rc=")?
                .parse()
                .map_err(|e| format!("CASE rc parse: {e}"))?;
            raw_cases.insert(label.clone(), (rc, Vec::new(), None, Vec::new()));
            cur_label = Some(label);
        } else if line == "AST" {
            mode = 1;
        } else if line == "DIAGS_BEGIN" {
            mode = 2;
        } else if line == "DIAGS_END" {
            mode = 0;
        } else if let Some(rest) = line.strip_prefix("DIAG0 ") {
            if let Some(label) = &cur_label {
                let nums: Vec<i64> = rest
                    .split_whitespace()
                    .map(|s| s.parse::<i64>().map_err(|e| format!("DIAG0: {e}")))
                    .collect::<Result<Vec<_>, _>>()?;
                if nums.len() == 4 {
                    raw_cases.get_mut(label).unwrap().2 =
                        Some((nums[0], nums[1] as usize, nums[2] as usize, nums[3]));
                }
            }
        } else if let Some(label) = &cur_label {
            let entry = raw_cases.get_mut(label).unwrap();
            match mode {
                1 => {
                    let cols: Vec<&str> = line.split(' ').collect();
                    if cols.len() != 7 {
                        return Err(format!("bad F AST row in `{label}`: {line}"));
                    }
                    let (st, en) = cols[3]
                        .split_once("..")
                        .ok_or_else(|| format!("bad span in `{line}`"))?;
                    let idx = entry.1.len();
                    entry.1.push(ObservedAstRow {
                        index: idx,
                        parent: cols[0].parse().map_err(|e| format!("parent: {e}"))?,
                        role: cols[1].to_string(),
                        kind: cols[2].to_string(),
                        start: st.parse().map_err(|e| format!("start: {e}"))?,
                        end: en.parse().map_err(|e| format!("end: {e}"))?,
                        first_child: None,
                        next_sibling: None,
                    });
                }
                2 => entry.3.push(line.to_string()),
                _ => {}
            }
        }
    }
    if !meta_checked {
        return Err("Layer F output missing META header".into());
    }

    let mut cases = BTreeMap::new();
    for (label, (rc, rows, diag0, rendered)) in raw_cases {
        let src = src_map
            .get(label.as_str())
            .copied()
            .ok_or_else(|| format!("unexpected Layer F case `{label}`"))?;
        let facts = build_frontend_source_facts("F", src, rc, &rows, diag0, &rendered)?;
        cases.insert(
            label.clone(),
            ObservedSourceCase {
                label,
                rc,
                rows,
                facts,
            },
        );
    }

    Ok(LayerObservationBatch {
        layer: "F".to_string(),
        config: approved.config.clone(),
        frontend_identity: approved.frontend_identity("F")?,
        graph,
        cases,
    })
}

fn parse_tree_batch_output(
    approved: &ApprovedClosure,
    graph: LayerGraphSummary,
    sources: &[(&str, &str)],
    out: &str,
) -> Result<LayerObservationBatch, String> {
    let src_map: BTreeMap<&str, &str> = sources.iter().copied().collect();
    let mut meta_checked = false;
    let mut cur_label: Option<String> = None;
    let mut raw_cases: BTreeMap<
        String,
        (
            i64,
            bool,
            Vec<ObservedAstRow>,
            Option<(i64, usize, usize, i64)>,
        ),
    > = BTreeMap::new();

    for line in out.lines() {
        if line.starts_with("TMETA ") {
            for needle in [
                "id=generated-auto-av",
                &format!("cv={}", approved.bundle.contract_version),
                &format!("domain_hash={}", approved.bundle.domain_map_hash),
            ] {
                if !line.contains(needle) {
                    return Err(format!(
                        "Layer T `{}` runtime TMETA missing `{needle}` in `{line}`",
                        approved.config
                    ));
                }
            }
            meta_checked = true;
        } else if let Some(rest) = line.strip_prefix("CASE ") {
            let parts: Vec<&str> = rest.split_whitespace().collect();
            if parts.len() < 5 {
                return Err(format!("malformed T CASE line: {line}"));
            }
            let label = parts[0].to_string();
            let rc: i64 = parts[1]
                .strip_prefix("rc=")
                .ok_or("T CASE rc=")?
                .parse()
                .map_err(|e| format!("T CASE rc parse: {e}"))?;
            let idx_ok = parts[4] == "index=true";
            raw_cases.insert(label.clone(), (rc, idx_ok, Vec::new(), None));
            cur_label = Some(label);
        } else if let Some(rest) = line.strip_prefix("DIAG0 ") {
            if let Some(label) = &cur_label {
                let nums: Vec<i64> = rest
                    .split_whitespace()
                    .map(|s| s.parse::<i64>().map_err(|e| format!("DIAG0: {e}")))
                    .collect::<Result<Vec<_>, _>>()?;
                if nums.len() == 4 {
                    raw_cases.get_mut(label).unwrap().3 =
                        Some((nums[0], nums[1] as usize, nums[2] as usize, nums[3]));
                }
            }
        } else if let Some(rest) = line.strip_prefix("ROW ") {
            let Some(label) = &cur_label else {
                return Err(format!("T ROW outside CASE: {line}"));
            };
            let src = src_map
                .get(label.as_str())
                .copied()
                .ok_or_else(|| format!("unexpected T case `{label}`"))?;
            let (head, maybe_leaf) = match rest.split_once(" leaf=<<") {
                Some((h, tail)) => (
                    h,
                    Some(
                        tail.strip_suffix(">>")
                            .ok_or_else(|| format!("T ROW missing >>: {line}"))?,
                    ),
                ),
                None => (rest, None),
            };
            let parts: Vec<&str> = head.split_whitespace().collect();
            if parts.len() != 8 {
                return Err(format!("T ROW unexpected field count: {line}"));
            }
            let idx: usize = parts[0].parse().map_err(|e| format!("T row idx: {e}"))?;
            let parent: i64 = parts[1]
                .strip_prefix("p=")
                .ok_or("p=")?
                .parse()
                .map_err(|e| format!("p: {e}"))?;
            let (st_s, en_s) = parts[2]
                .strip_prefix("span=")
                .ok_or("span=")?
                .split_once("..")
                .ok_or("span ..")?;
            let start: usize = st_s.parse().map_err(|e| format!("start: {e}"))?;
            let end: usize = en_s.parse().map_err(|e| format!("end: {e}"))?;
            let kind = parts[3].strip_prefix("kind=").ok_or("kind=")?.to_string();
            let role = parts[4].strip_prefix("role=").ok_or("role=")?.to_string();
            let first_child: i64 = parts[5]
                .strip_prefix("first=")
                .ok_or("first=")?
                .parse()
                .map_err(|e| format!("first: {e}"))?;
            let next_sibling: i64 = parts[6]
                .strip_prefix("next=")
                .ok_or("next=")?
                .parse()
                .map_err(|e| format!("next: {e}"))?;
            let slen: usize = parts[7]
                .strip_prefix("slen=")
                .ok_or("slen=")?
                .parse()
                .map_err(|e| format!("slen: {e}"))?;
            let slice = src.get(start..end).ok_or_else(|| {
                format!("T `{label}` row {idx} span {start}..{end} invalid UTF-8 in source")
            })?;
            if slen != slice.len() {
                return Err(format!(
                    "T `{label}` row {idx} spelling len {slen} != slice len {}",
                    slice.len()
                ));
            }
            if let Some(leaf_text) = maybe_leaf {
                if leaf_text != slice {
                    return Err(format!(
                        "T `{label}` row {idx} leaf spelling {leaf_text:?} != source slice {slice:?}"
                    ));
                }
            }
            raw_cases.get_mut(label).unwrap().2.push(ObservedAstRow {
                index: idx,
                parent,
                role,
                kind,
                start,
                end,
                first_child: Some(first_child),
                next_sibling: Some(next_sibling),
            });
        }
    }
    if !meta_checked {
        return Err("Layer T output missing TMETA header".into());
    }

    let mut cases = BTreeMap::new();
    for (label, (rc, idx_ok, rows, diag0)) in raw_cases {
        let src = src_map
            .get(label.as_str())
            .copied()
            .ok_or_else(|| format!("unexpected Layer T case `{label}`"))?;
        if rc >= 0 {
            if !idx_ok {
                return Err(format!("Layer T `{label}` build_child_index failed"));
            }
            verify_tree_child_links(&label, &rows)?;
        }
        let rendered = if diag0.is_some() {
            vec!["Layer T syntax rejection".to_string()]
        } else {
            Vec::new()
        };
        let facts = build_frontend_source_facts("T", src, rc, &rows, diag0, &rendered)?;
        cases.insert(
            label.clone(),
            ObservedSourceCase {
                label,
                rc,
                rows,
                facts,
            },
        );
    }

    Ok(LayerObservationBatch {
        layer: "T".to_string(),
        config: approved.config.clone(),
        frontend_identity: approved.frontend_identity("T")?,
        graph,
        cases,
    })
}

fn verify_tree_child_links(label: &str, rows: &[ObservedAstRow]) -> Result<(), String> {
    let mut expected_children: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for r in rows {
        if r.parent >= 0 {
            expected_children
                .entry(r.parent as usize)
                .or_default()
                .push(r.index);
        }
    }
    for r in rows {
        let mut observed = Vec::new();
        let mut cur = r.first_child.unwrap_or(-1);
        let mut guard = 0usize;
        while cur >= 0 {
            let c = cur as usize;
            observed.push(c);
            cur = rows[c].next_sibling.unwrap_or(-1);
            guard += 1;
            if guard > rows.len() {
                return Err(format!(
                    "Layer T `{label}` sibling cycle at row {}",
                    r.index
                ));
            }
        }
        let want = expected_children.get(&r.index).cloned().unwrap_or_default();
        if observed != want {
            return Err(format!(
                "Layer T `{label}` row {} child chain {:?} != expected {:?}",
                r.index, observed, want
            ));
        }
    }
    Ok(())
}

/// Project real Layer F or Layer T AST rows into neutral `FrontendSourceFacts`
/// (function declarations, exact author byte spans, parameter names, and
/// direct call targets).
fn build_frontend_source_facts(
    layer: &str,
    source: &str,
    rc: i64,
    rows: &[ObservedAstRow],
    diag0: Option<(i64, usize, usize, i64)>,
    rendered_diags: &[String],
) -> Result<FrontendSourceFacts, String> {
    let source_sha256 = sha256_hex(source.as_bytes());
    if rc < 0 {
        let mut syntax_diagnostics = Vec::new();
        if let Some((code, start, end, _)) = diag0 {
            let span = ServiceByteSpan {
                start: start as u64,
                end: end as u64,
            };
            let msg = rendered_diags.first().cloned().unwrap_or_else(|| {
                format!("frontend strict parse rejected (rc={rc}, code={code})")
            });
            syntax_diagnostics.push(ServiceDiagnosticItem {
                stage: "text".to_string(),
                code: format!("frontend.syntax.{code}"),
                message: msg,
                span: Some(span),
                file_id: None,
                slice: span.slice(source).map(|s| s.to_string()),
                owner: None,
            });
        } else {
            syntax_diagnostics.push(ServiceDiagnosticItem {
                stage: "text".to_string(),
                code: format!("frontend.rc.{rc}"),
                message: format!("frontend strict parse rejected (rc={rc})"),
                span: None,
                file_id: None,
                slice: None,
                owner: None,
            });
        }
        return Ok(FrontendSourceFacts {
            layer: layer.to_string(),
            source_sha256,
            row_count: rows.len(),
            functions: Vec::new(),
            syntax_diagnostics,
        });
    }

    let mut children: Vec<Vec<usize>> = vec![Vec::new(); rows.len()];
    for r in rows {
        if r.parent >= 0 {
            let p = r.parent as usize;
            if p < rows.len() {
                children[p].push(r.index);
            }
        }
    }

    let child_with_kind = |parent_idx: usize, want: &str| -> Option<usize> {
        children[parent_idx]
            .iter()
            .copied()
            .find(|&c| rows[c].kind == want)
    };
    let child_with_role = |parent_idx: usize, want: &str| -> Option<usize> {
        children[parent_idx]
            .iter()
            .copied()
            .find(|&c| rows[c].role == want)
    };

    let direct_callee_of = |call_idx: usize| -> Option<usize> {
        // Follows `aac/semantics/binding.at::call_postfix` + `direct_callee`.
        let mut unary = *children[call_idx].first()?;
        let postfix = if rows[unary].kind == "postfix" {
            unary
        } else {
            while let Some(op) = child_with_role(unary, "operand") {
                unary = op;
            }
            child_with_kind(unary, "postfix-expr")
                .or_else(|| child_with_kind(unary, "condition-postfix"))
                .unwrap_or(unary)
        };
        let atom = *children[postfix].first()?;
        if rows[atom].kind == "ident" {
            return Some(atom);
        }
        child_with_kind(atom, "ident")
    };

    let mut functions = Vec::new();
    for r in rows {
        if r.kind != "fn-item" {
            continue;
        }
        let tail = child_with_kind(r.index, "fn-tail").unwrap_or(r.index);
        let name_row = child_with_role(tail, "name").ok_or_else(|| {
            format!(
                "Layer {layer}: fn-item at {}..{} missing `name` child",
                r.start, r.end
            )
        })?;
        let name_slice = source
            .get(rows[name_row].start..rows[name_row].end)
            .ok_or("invalid fn name span")?;
        let body_row = find_descendant_kind(rows, &children, tail, "block")
            .ok_or_else(|| format!("Layer {layer}: fn `{name_slice}` missing `block` body row"))?;

        // Collect parameter names from parameter nodes before body.
        let mut param_names = Vec::new();
        let mut pstack = vec![tail];
        while let Some(node) = pstack.pop() {
            if node == body_row {
                continue;
            }
            if rows[node].kind == "param" || rows[node].kind == "fn-param" {
                if let Some(pn) = child_with_role(node, "name") {
                    if let Some(sl) = source.get(rows[pn].start..rows[pn].end) {
                        param_names.push(sl.to_string());
                    }
                }
                continue;
            }
            for &c in children[node].iter().rev() {
                pstack.push(c);
            }
        }

        // Collect direct calls inside `body_row` in preorder source order.
        let mut direct_calls = Vec::new();
        let mut bstack = vec![body_row];
        while let Some(node) = bstack.pop() {
            if node != body_row
                && (rows[node].kind == "fn-item" || rows[node].kind == "nested-fn-stmt")
            {
                continue;
            }
            if rows[node].kind == "call" {
                if let Some(callee_row) = direct_callee_of(node) {
                    if let Some(callee_str) =
                        source.get(rows[callee_row].start..rows[callee_row].end)
                    {
                        direct_calls.push(FrontendCallFact {
                            callee: callee_str.to_string(),
                            call_span: ServiceByteSpan {
                                start: rows[node].start as u64,
                                end: rows[node].end as u64,
                            },
                            callee_span: ServiceByteSpan {
                                start: rows[callee_row].start as u64,
                                end: rows[callee_row].end as u64,
                            },
                        });
                    }
                }
            }
            for &c in children[node].iter().rev() {
                bstack.push(c);
            }
        }

        functions.push(FrontendFunctionFact {
            name: name_slice.to_string(),
            item_span: ServiceByteSpan {
                start: r.start as u64,
                end: r.end as u64,
            },
            name_span: ServiceByteSpan {
                start: rows[name_row].start as u64,
                end: rows[name_row].end as u64,
            },
            body_span: ServiceByteSpan {
                start: rows[body_row].start as u64,
                end: rows[body_row].end as u64,
            },
            param_names,
            direct_calls,
        });
    }

    Ok(FrontendSourceFacts {
        layer: layer.to_string(),
        source_sha256,
        row_count: rows.len(),
        functions,
        syntax_diagnostics: Vec::new(),
    })
}

fn find_descendant_kind(
    rows: &[ObservedAstRow],
    children: &[Vec<usize>],
    root: usize,
    want: &str,
) -> Option<usize> {
    let mut stack = vec![root];
    while let Some(n) = stack.pop() {
        if n != root && rows[n].kind == want {
            return Some(n);
        }
        for &c in children[n].iter().rev() {
            stack.push(c);
        }
    }
    None
}
