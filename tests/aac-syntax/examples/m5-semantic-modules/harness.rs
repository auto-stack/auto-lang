//! PLAN-1464 standalone verification harness for Layer F (`semantic_frontend`)
//! and Layer T (`semantic_tree`) module boundaries.
//!
//! Strictly calls ONLY the public `m4_profiles::reopen_assembled_profile`
//! entrypoint for disk approval, selects subsets purely from the approved
//! in-memory closure by module name, never modifies approved bundles, locks,
//! or generated modules, and runs every compile/bind/AV execution in-process.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use ace_aac_syntax_conformance::m4_profiles::{
    reopen_assembled_profile, ValidatedBundle, AACE_FRONTEND_FILES, ASSEMBLED_CLOSURE_FILES,
    ASSEMBLED_MANIFEST_FILE,
};
use ace_aac_syntax_conformance::BUDGET;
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
use serde_json::{json, Value as JsonValue};

use crate::fixtures::{
    config_spec, render_frontend_driver, render_tree_driver, ConfigSpec, ExpectedRole,
    ExpectedSlice,
};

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

const CANONICAL_PAGED: &str = include_str!("../../../../aac/support/paged.at");
const CANONICAL_GENERATED_FRONTEND: &str = include_str!("../../aace_generated_frontend.at");
const CANONICAL_HANDWRITTEN_FRONTEND: &str =
    include_str!("../../../../aac/semantics/semantic_frontend.at");
const CANONICAL_SEMANTIC_TREE: &str = include_str!("../../../../aac/semantics/semantic_tree.at");

static SCRATCH_SEQ: AtomicU64 = AtomicU64::new(0);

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

#[derive(Debug, Clone)]
pub struct DiskRefusal {
    pub case: String,
    pub error: String,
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

#[derive(Debug, Clone)]
pub struct NegativeResult {
    pub case: String,
    pub stage: &'static str,
    pub caller: String,
    pub target: String,
    pub detail: String,
}

#[derive(Debug, Clone)]
pub struct V01Report {
    pub grammar_id: String,
    pub modules_digest: String,
    pub files: Vec<FileAudit>,
    pub disk_refusals: Vec<DiskRefusal>,
    pub elapsed_secs: f64,
}

#[derive(Debug, Clone)]
pub struct V02Report {
    pub graph: LayerGraphSummary,
    pub full_parity_matched: bool,
    pub empty_roles_rows: usize,
    pub with_roles_rows: usize,
    pub with_roles_count: usize,
    pub illegal_rc: i64,
    pub elapsed_secs: f64,
}

#[derive(Debug, Clone)]
pub struct V03Report {
    pub graph: LayerGraphSummary,
    pub full_parity_matched: bool,
    pub single_rows: usize,
    pub pair_ab_rows: usize,
    pub pair_ab2_rows: usize,
    pub pair_ba_rows: usize,
    pub bad_rc: i64,
    pub elapsed_secs: f64,
}

#[derive(Debug, Clone)]
pub struct V04Report {
    pub negatives: Vec<NegativeResult>,
    pub restored_f_ok: bool,
    pub restored_t_ok: bool,
    pub full_closure_ok: bool,
    pub elapsed_secs: f64,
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

/// Strictly reopen an assembled directory via `m4_profiles::reopen_assembled_profile`,
/// then audit every module's exact name, source origin, byte size, and SHA-256.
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
    let manifest: JsonValue =
        serde_json::from_str(&manifest_raw).map_err(|e| format!("parse manifest.json: {e}"))?;
    let manifest_files = manifest["files"]
        .as_array()
        .ok_or("manifest.json missing `files` array")?;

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
            let entry = manifest_files
                .iter()
                .find(|v| v["name"].as_str() == Some(*expected_name))
                .ok_or_else(|| {
                    format!("manifest.json missing generated entry `{expected_name}`")
                })?;
            let m_sha = entry["sha256"].as_str().unwrap_or("");
            let m_bytes = entry["bytes"].as_u64().unwrap_or(0) as usize;
            if m_sha != actual_sha || m_bytes != src.len() {
                return Err(format!(
                    "generated module `{expected_name}` disagrees with manifest.json: actual ({}, {actual_sha}) != manifest ({m_bytes}, {m_sha})",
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

fn build_package_inputs(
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

fn default_caps(needs_in: bool) -> Vec<String> {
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

fn summarize_bound_graph(layer: &str, bound: &BoundPackages) -> LayerGraphSummary {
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

    // Reachable symbols from `app::main` entry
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

    // Compile (which performs full bind_packages_auto + typecheck + verify) once,
    // and extract the exact bound graph from `product.bound`.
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

fn copy_dir_files(src: &Path, dst: &Path) -> Result<(), String> {
    std::fs::create_dir_all(dst).map_err(|e| format!("mkdir {}: {e}", dst.display()))?;
    for entry in std::fs::read_dir(src).map_err(|e| format!("read_dir {}: {e}", src.display()))? {
        let entry = entry.map_err(|e| format!("dir entry: {e}"))?;
        let path = entry.path();
        if entry
            .file_type()
            .map_err(|e| format!("file_type {}: {e}", path.display()))?
            .is_file()
        {
            let target = dst.join(entry.file_name());
            std::fs::copy(&path, &target)
                .map_err(|e| format!("copy {} -> {}: {e}", path.display(), target.display()))?;
        }
    }
    Ok(())
}

fn make_temp_work_dir(scratch_root: &Path, label: &str) -> Result<PathBuf, String> {
    let seq = SCRATCH_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = scratch_root.join(format!("m5sm-{label}-{}-{seq}", std::process::id()));
    if dir.exists() {
        std::fs::remove_dir_all(&dir).map_err(|e| format!("clean {}: {e}", dir.display()))?;
    }
    std::fs::create_dir_all(&dir).map_err(|e| format!("mkdir {}: {e}", dir.display()))?;
    Ok(dir)
}

/// V-01: strict reopen + per-file source/SHA-256 verification + disk-level
/// negative controls on isolated copies (missing file, byte tamper, config
/// swap, handwritten `semantic_frontend.at` substitution, and refusal to build
/// F/T from an incomplete directory).
pub fn run_v01(
    config: &str,
    dir: &Path,
    other_config: &str,
    other_dir: &Path,
    scratch_root: &Path,
) -> Result<(ApprovedClosure, V01Report), String> {
    let start = Instant::now();
    let approved = approve_assembled_profile(config, dir)?;
    let work = make_temp_work_dir(scratch_root, &format!("v01-{config}"))?;
    let mut refusals = Vec::new();

    let expect_disk_reject =
        |case: &str, target_cfg: &str, target_dir: &Path| -> Result<DiskRefusal, String> {
            match approve_assembled_profile(target_cfg, target_dir) {
                Ok(_) => Err(format!(
                    "V-01 disk control `{case}` unexpectedly succeeded for `{target_cfg}`"
                )),
                Err(err) => Ok(DiskRefusal {
                    case: case.to_string(),
                    error: err,
                }),
            }
        };

    // 1. Delete semantic_tree.at (cannot build F directly from incomplete dir!)
    let d_missing_tree = work.join("missing_semantic_tree");
    copy_dir_files(dir, &d_missing_tree)?;
    std::fs::remove_file(d_missing_tree.join("semantic_tree.at"))
        .map_err(|e| format!("remove semantic_tree.at: {e}"))?;
    let r = expect_disk_reject("delete_semantic_tree_at", config, &d_missing_tree)?;
    if !r.error.contains("semantic_tree.at") {
        return Err(format!(
            "missing semantic_tree.at refusal did not name file: {}",
            r.error
        ));
    }
    refusals.push(r);

    // 2. Delete aace_gen_parser.at
    let d_missing_gen = work.join("missing_gen_parser");
    copy_dir_files(dir, &d_missing_gen)?;
    std::fs::remove_file(d_missing_gen.join("aace_gen_parser.at"))
        .map_err(|e| format!("remove aace_gen_parser.at: {e}"))?;
    let r = expect_disk_reject("delete_aace_gen_parser_at", config, &d_missing_gen)?;
    if !r.error.contains("aace_gen_parser.at") {
        return Err(format!(
            "missing aace_gen_parser.at refusal did not name file: {}",
            r.error
        ));
    }
    refusals.push(r);

    // 3. Delete profile_identity.at (cannot skip identity before approval!)
    let d_missing_id = work.join("missing_profile_identity");
    copy_dir_files(dir, &d_missing_id)?;
    std::fs::remove_file(d_missing_id.join("profile_identity.at"))
        .map_err(|e| format!("remove profile_identity.at: {e}"))?;
    let r = expect_disk_reject("delete_profile_identity_at", config, &d_missing_id)?;
    if !r.error.contains("profile_identity.at") {
        return Err(format!(
            "missing profile_identity.at refusal did not name file: {}",
            r.error
        ));
    }
    refusals.push(r);

    // 4. Delete manifest.json
    let d_missing_manifest = work.join("missing_manifest");
    copy_dir_files(dir, &d_missing_manifest)?;
    std::fs::remove_file(d_missing_manifest.join("manifest.json"))
        .map_err(|e| format!("remove manifest.json: {e}"))?;
    let r = expect_disk_reject("delete_manifest_json", config, &d_missing_manifest)?;
    if !r.error.contains("manifest.json") {
        return Err(format!(
            "missing manifest.json refusal did not name file: {}",
            r.error
        ));
    }
    refusals.push(r);

    // 5. Byte tamper in generated module aace_gen_kinds.at
    let d_tamper_kinds = work.join("tamper_kinds");
    copy_dir_files(dir, &d_tamper_kinds)?;
    let kinds_path = d_tamper_kinds.join("aace_gen_kinds.at");
    let mut kinds_bytes = std::fs::read(&kinds_path).map_err(|e| format!("read kinds: {e}"))?;
    kinds_bytes.extend_from_slice(b"\n// tampered\n");
    std::fs::write(&kinds_path, &kinds_bytes).map_err(|e| format!("write kinds: {e}"))?;
    let r = expect_disk_reject("tamper_aace_gen_kinds_at", config, &d_tamper_kinds)?;
    if !r.error.contains("aace_gen_kinds.at") {
        return Err(format!(
            "tamper aace_gen_kinds.at refusal did not name file: {}",
            r.error
        ));
    }
    refusals.push(r);

    // 6. Byte tamper in semantic_frontend.at
    let d_tamper_fe = work.join("tamper_semantic_frontend");
    copy_dir_files(dir, &d_tamper_fe)?;
    let fe_path = d_tamper_fe.join("semantic_frontend.at");
    let mut fe_bytes = std::fs::read(&fe_path).map_err(|e| format!("read fe: {e}"))?;
    fe_bytes.extend_from_slice(b"\n// tampered\n");
    std::fs::write(&fe_path, &fe_bytes).map_err(|e| format!("write fe: {e}"))?;
    let r = expect_disk_reject("tamper_semantic_frontend_at", config, &d_tamper_fe)?;
    if !r.error.contains("semantic_frontend.at") {
        return Err(format!(
            "tamper semantic_frontend.at refusal did not name file: {}",
            r.error
        ));
    }
    refusals.push(r);

    // 7. Substitute handwritten aac/semantics/semantic_frontend.at
    let d_handwritten = work.join("substitute_handwritten_frontend");
    copy_dir_files(dir, &d_handwritten)?;
    std::fs::write(
        d_handwritten.join("semantic_frontend.at"),
        CANONICAL_HANDWRITTEN_FRONTEND.as_bytes(),
    )
    .map_err(|e| format!("write handwritten semantic_frontend.at: {e}"))?;
    let r = expect_disk_reject(
        "substitute_handwritten_semantic_frontend",
        config,
        &d_handwritten,
    )?;
    if !r.error.contains("semantic_frontend.at") {
        return Err(format!(
            "handwritten substitution refusal did not name semantic_frontend.at: {}",
            r.error
        ));
    }
    refusals.push(r);

    // 8. Swap profile config (open other_dir as config)
    let r = expect_disk_reject(
        &format!("swap_profile_{other_config}_as_{config}"),
        config,
        other_dir,
    )?;
    refusals.push(r);

    let _ = std::fs::remove_dir_all(&work);

    let report = V01Report {
        grammar_id: approved.bundle.grammar_id.clone(),
        modules_digest: approved.bundle.modules_digest.clone(),
        files: approved.audit.clone(),
        disk_refusals: refusals,
        elapsed_secs: start.elapsed().as_secs_f64(),
    };
    Ok((approved, report))
}

#[derive(Debug, Clone)]
struct ParsedAstRow {
    parent: i64,
    role: String,
    kind: String,
    start: usize,
    end: usize,
    sid: i64,
    oid: i64,
}

#[derive(Debug, Clone)]
struct ParsedRoleRow {
    row_idx: usize,
    kind: String,
    role: String,
    start: usize,
    end: usize,
}

#[derive(Debug, Clone)]
struct ParsedFrontendCase {
    rc: i64,
    rows: usize,
    diag_len: usize,
    role_rows: usize,
    ast: Vec<ParsedAstRow>,
    roles: Vec<ParsedRoleRow>,
    diag0: Option<(i64, usize, usize, i64)>,
    diags_rendered: Vec<String>,
}

fn parse_frontend_output(
    out: &str,
) -> Result<
    (
        String,
        String,
        Vec<(usize, String)>,
        BTreeMap<String, ParsedFrontendCase>,
    ),
    String,
> {
    let mut meta_line = String::new();
    let mut queries_line = String::new();
    let mut role_defs = Vec::new();
    let mut cases: BTreeMap<String, ParsedFrontendCase> = BTreeMap::new();
    let mut cur_name: Option<String> = None;
    let mut mode = 0u8; // 0=none, 1=ast, 2=roles, 3=diags

    for line in out.lines() {
        if line.starts_with("META ") {
            meta_line = line.to_string();
        } else if line.starts_with("QUERIES ") {
            queries_line = line.to_string();
        } else if let Some(rest) = line.strip_prefix("ROLE_DEF ") {
            let mut sp = rest.splitn(2, ' ');
            let idx: usize = sp
                .next()
                .ok_or("ROLE_DEF missing idx")?
                .parse()
                .map_err(|e| format!("ROLE_DEF idx: {e}"))?;
            let name = sp.next().ok_or("ROLE_DEF missing name")?.to_string();
            role_defs.push((idx, name));
        } else if let Some(rest) = line.strip_prefix("CASE ") {
            mode = 0;
            let parts: Vec<&str> = rest.split_whitespace().collect();
            if parts.len() < 5 {
                return Err(format!("malformed CASE line: {line}"));
            }
            let name = parts[0].to_string();
            let parse_kv = |tok: &str, key: &str| -> Result<i64, String> {
                tok.strip_prefix(key)
                    .ok_or_else(|| format!("expected `{key}` in `{line}`"))?
                    .parse::<i64>()
                    .map_err(|e| format!("parse `{key}` in `{line}`: {e}"))
            };
            let rc = parse_kv(parts[1], "rc=")?;
            let rows = parse_kv(parts[2], "rows=")? as usize;
            let diag_len = parse_kv(parts[3], "diag_len=")? as usize;
            let role_rows = parse_kv(parts[4], "role_rows=")? as usize;
            cases.insert(
                name.clone(),
                ParsedFrontendCase {
                    rc,
                    rows,
                    diag_len,
                    role_rows,
                    ast: Vec::new(),
                    roles: Vec::new(),
                    diag0: None,
                    diags_rendered: Vec::new(),
                },
            );
            cur_name = Some(name);
        } else if line == "AST" {
            mode = 1;
        } else if line == "ROLES_BEGIN" {
            mode = 2;
        } else if line == "ROLES_END" || line == "DIAGS_END" {
            mode = 0;
        } else if line == "DIAGS_BEGIN" {
            mode = 3;
        } else if let Some(rest) = line.strip_prefix("DIAG0 ") {
            if let Some(name) = &cur_name {
                let nums: Vec<i64> = rest
                    .split_whitespace()
                    .map(|s| s.parse::<i64>().map_err(|e| format!("DIAG0 parse: {e}")))
                    .collect::<Result<Vec<_>, _>>()?;
                if nums.len() != 4 {
                    return Err(format!("DIAG0 expected 4 ints: {line}"));
                }
                cases.get_mut(name).unwrap().diag0 =
                    Some((nums[0], nums[1] as usize, nums[2] as usize, nums[3]));
            }
        } else if let Some(name) = &cur_name {
            let entry = cases.get_mut(name).unwrap();
            match mode {
                1 => {
                    let cols: Vec<&str> = line.split(' ').collect();
                    if cols.len() != 7 {
                        return Err(format!("bad AST line in `{name}`: {line}"));
                    }
                    let (st, en) = cols[3]
                        .split_once("..")
                        .ok_or_else(|| format!("bad span in `{line}`"))?;
                    entry.ast.push(ParsedAstRow {
                        parent: cols[0].parse().map_err(|e| format!("parent: {e}"))?,
                        role: cols[1].to_string(),
                        kind: cols[2].to_string(),
                        start: st.parse().map_err(|e| format!("start: {e}"))?,
                        end: en.parse().map_err(|e| format!("end: {e}"))?,
                        sid: cols[4].parse().map_err(|e| format!("sid: {e}"))?,
                        oid: cols[5].parse().map_err(|e| format!("oid: {e}"))?,
                    });
                }
                2 => {
                    let cols: Vec<&str> = line.split(' ').collect();
                    if cols.len() != 4 {
                        return Err(format!("bad ROLE line in `{name}`: {line}"));
                    }
                    let (st, en) = cols[3]
                        .split_once("..")
                        .ok_or_else(|| format!("bad role span in `{line}`"))?;
                    entry.roles.push(ParsedRoleRow {
                        row_idx: cols[0].parse().map_err(|e| format!("row_idx: {e}"))?,
                        kind: cols[1].to_string(),
                        role: cols[2].to_string(),
                        start: st.parse().map_err(|e| format!("rstart: {e}"))?,
                        end: en.parse().map_err(|e| format!("rend: {e}"))?,
                    });
                }
                3 => {
                    entry.diags_rendered.push(line.to_string());
                }
                _ => {}
            }
        }
    }
    Ok((meta_line, queries_line, role_defs, cases))
}

fn verify_expected_slices(
    label: &str,
    source: &str,
    rows: &[ParsedAstRow],
    expected: &[ExpectedSlice],
) -> Result<(), String> {
    for exp in expected {
        let matched = rows.iter().any(|r| {
            let actual_slice = source.get(r.start..r.end).unwrap_or("<out-of-bounds>");
            let parent_ok = match exp.parent_kind {
                None => r.parent == -1,
                Some(pk) => {
                    r.parent >= 0 && rows.get(r.parent as usize).is_some_and(|p| p.kind == pk)
                }
            };
            parent_ok && r.role == exp.field_role && r.kind == exp.kind && actual_slice == exp.slice
        });
        if !matched {
            let preview: Vec<String> = rows
                .iter()
                .take(12)
                .map(|r| {
                    let pk = if r.parent >= 0 {
                        rows.get(r.parent as usize)
                            .map(|p| p.kind.as_str())
                            .unwrap_or("?")
                    } else {
                        "None"
                    };
                    let sl = source.get(r.start..r.end).unwrap_or("<oob>");
                    format!(
                        "(p={pk}, f={}, k={}, {}..{}={sl:?})",
                        r.role, r.kind, r.start, r.end
                    )
                })
                .collect();
            return Err(format!(
                "{label}: missing hand-expected AST slice parent={:?} field=`{}` kind=`{}` slice={:?}; first rows: {}",
                exp.parent_kind,
                exp.field_role,
                exp.kind,
                exp.slice,
                preview.join(", ")
            ));
        }
    }
    Ok(())
}

fn verify_expected_roles(
    label: &str,
    source: &str,
    ast: &[ParsedAstRow],
    roles: &[ParsedRoleRow],
    expected: &[ExpectedRole],
) -> Result<(), String> {
    for exp in expected {
        let matched = roles.iter().any(|r| {
            let actual_slice = source.get(r.start..r.end).unwrap_or("<out-of-bounds>");
            let row_matches = ast
                .get(r.row_idx)
                .is_some_and(|a| a.kind == r.kind && a.start == r.start && a.end == r.end);
            row_matches && r.kind == exp.kind && r.role == exp.role && actual_slice == exp.slice
        });
        if !matched {
            return Err(format!(
                "{label}: missing hand-expected domain role kind=`{}` role=`{}` slice={:?}",
                exp.kind, exp.role, exp.slice
            ));
        }
    }
    Ok(())
}

fn assert_frontend_graph(graph: &LayerGraphSummary) -> Result<(), String> {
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

fn assert_frontend_output(
    spec: &ConfigSpec,
    out: &str,
) -> Result<(usize, usize, usize, i64), String> {
    let (meta, queries, role_defs, cases) = parse_frontend_output(out)?;
    let expected_meta_pieces = [
        "id=generated-auto-av",
        "cv=2",
        "page=256",
        "host_page=32768",
        "max_bytes=524288",
        &format!("grammar={}", spec.grammar_name),
        "codec=6",
        &format!("overlays={}", spec.overlay_count),
        &format!("tokens={}", spec.n_tokens),
        &format!("rules={}", spec.n_rules),
        &format!("fields={}", spec.n_fields),
        &format!("roles={}", spec.n_domain_roles),
        &format!("domain_hash={}", spec.domain_map_hash),
    ];
    for piece in expected_meta_pieces {
        if !meta.contains(piece) {
            return Err(format!(
                "Layer F `{}` META missing `{piece}` in `{meta}`",
                spec.config
            ));
        }
    }
    for piece in [
        "rbase=2097152",
        "prog_name=program",
        "prog_len=7",
        "prog_is=true",
        "f3=name",
        "f3_len=4",
        "f3_is=true",
        "prog_role_id=-1",
        "prog_role= ",
        &format!("probe_role={}", spec.probe_role_name),
    ] {
        if !queries.contains(piece) {
            return Err(format!(
                "Layer F `{}` QUERIES missing `{piece}` in `{queries}`",
                spec.config
            ));
        }
    }
    let expected_defs: Vec<(usize, String)> = spec
        .role_defs
        .iter()
        .map(|(i, n)| (*i, (*n).to_string()))
        .collect();
    if role_defs != expected_defs {
        return Err(format!(
            "Layer F `{}` role defs mismatch: got {:?}, expected {:?}",
            spec.config, role_defs, expected_defs
        ));
    }

    // Legal empty roles case: must distinguish legal empty roles (role_rows==0)
    // from missing role table (META already proved roles==spec.n_domain_roles > 0
    // and non-empty domain_hash).
    let empty_case = cases
        .get("legal_empty_roles")
        .ok_or("missing `legal_empty_roles` case")?;
    if empty_case.rc <= 0
        || empty_case.diag_len != 0
        || empty_case.role_rows != 0
        || !empty_case.roles.is_empty()
    {
        return Err(format!(
            "Layer F `{}` legal_empty_roles unexpected counts: rc={} diag={} role_rows={}",
            spec.config, empty_case.rc, empty_case.diag_len, empty_case.role_rows
        ));
    }
    if empty_case
        .ast
        .first()
        .is_none_or(|r0| r0.parent != -1 || r0.role != "_" || r0.kind != "program")
    {
        return Err(
            "Layer F legal_empty_roles root row is not (parent=-1, role=_, kind=program)".into(),
        );
    }
    if empty_case.ast.iter().any(|r| r.sid != 7 || r.oid != 3) {
        return Err(
            "Layer F legal_empty_roles did not preserve sid=7/oid=3 on all AST rows".into(),
        );
    }
    verify_expected_slices(
        &format!("F/{}/legal_empty_roles", spec.config),
        spec.sample_empty_roles,
        &empty_case.ast,
        spec.empty_roles_expected_slices,
    )?;

    // Legal with domain roles case
    let role_case = cases
        .get("legal_with_roles")
        .ok_or("missing `legal_with_roles` case")?;
    if role_case.rc <= 0
        || role_case.diag_len != 0
        || role_case.role_rows < spec.with_roles_expected_roles.len()
    {
        return Err(format!(
            "Layer F `{}` legal_with_roles unexpected counts: rc={} diag={} role_rows={}",
            spec.config, role_case.rc, role_case.diag_len, role_case.role_rows
        ));
    }
    if role_case.ast.iter().any(|r| r.sid != 9 || r.oid != 4) {
        return Err("Layer F legal_with_roles did not preserve sid=9/oid=4 on all AST rows".into());
    }
    verify_expected_slices(
        &format!("F/{}/legal_with_roles", spec.config),
        spec.sample_with_roles,
        &role_case.ast,
        spec.with_roles_expected_slices,
    )?;
    verify_expected_roles(
        &format!("F/{}/legal_with_roles", spec.config),
        spec.sample_with_roles,
        &role_case.ast,
        &role_case.roles,
        spec.with_roles_expected_roles,
    )?;

    // Illegal syntax case: strict admission returns -7, 0 AST rows, non-empty diagnostics
    let bad_case = cases
        .get("illegal_syntax")
        .ok_or("missing `illegal_syntax` case")?;
    if bad_case.rc != -7 || bad_case.rows != 0 || !bad_case.ast.is_empty() || bad_case.diag_len < 4
    {
        return Err(format!(
            "Layer F `{}` illegal_syntax unexpected result: rc={} rows={} diag_len={}",
            spec.config, bad_case.rc, bad_case.rows, bad_case.diag_len
        ));
    }
    let Some((_, st, en, _)) = bad_case.diag0 else {
        return Err("Layer F illegal_syntax missing DIAG0".into());
    };
    if (st, en) != spec.illegal_first_diag_span {
        return Err(format!(
            "Layer F `{}` illegal_syntax first diag span {st}..{en} != expected {}..{}",
            spec.config, spec.illegal_first_diag_span.0, spec.illegal_first_diag_span.1
        ));
    }
    let first_rendered = bad_case
        .diags_rendered
        .first()
        .ok_or("Layer F illegal_syntax missing rendered diagnostics")?;
    if !first_rendered.contains(spec.illegal_first_diag_substr) {
        return Err(format!(
            "Layer F `{}` illegal_syntax first diagnostic `{first_rendered}` missing `{}`",
            spec.config, spec.illegal_first_diag_substr
        ));
    }

    Ok((
        empty_case.rows,
        role_case.rows,
        role_case.role_rows,
        bad_case.rc,
    ))
}

/// Execute Layer F standalone (7 modules, 0 std modules) and verify against
/// hand-written expectations.
pub fn run_v02_standalone(
    approved: &ApprovedClosure,
) -> Result<(LayerGraphSummary, String, (usize, usize, usize, i64)), String> {
    let spec = config_spec(&approved.config)?;
    let driver = render_frontend_driver(spec)?;
    let f_files = select_modules_in_memory(approved, &FRONTEND_CLOSURE_MODULES)?;
    let (graph, out) = bind_compile_and_exec(
        &format!("v02-f-{}", approved.config),
        "F",
        &f_files,
        &driver,
        &[],
    )?;
    assert_frontend_graph(&graph)?;
    let counts = assert_frontend_output(spec, &out)?;
    Ok((graph, out, counts))
}

pub fn run_v02(approved: &ApprovedClosure) -> Result<V02Report, String> {
    let start = Instant::now();
    let approved_f = approved.clone();
    let approved_full = approved.clone();
    let h_f = std::thread::Builder::new()
        .name(format!("v02-f-{}", approved.config))
        .stack_size(32 * 1024 * 1024)
        .spawn(move || run_v02_standalone(&approved_f))
        .map_err(|e| format!("spawn v02-f: {e}"))?;
    let h_full = std::thread::Builder::new()
        .name(format!("v02-full-{}", approved.config))
        .stack_size(32 * 1024 * 1024)
        .spawn(move || {
            let spec = config_spec(&approved_full.config)?;
            let driver = render_frontend_driver(spec)?;
            let full_files = select_modules_in_memory(&approved_full, &ASSEMBLED_CLOSURE_FILES)?;
            let (_g, full_out) = bind_compile_and_exec(
                &format!("v02-full-{}", approved_full.config),
                "FULL",
                &full_files,
                &driver,
                &TREE_STD_DEPS,
            )?;
            Ok::<String, String>(full_out)
        })
        .map_err(|e| format!("spawn v02-full: {e}"))?;
    let (graph, f_out, (empty_rows, with_rows, role_count, illegal_rc)) = h_f
        .join()
        .map_err(|_| "v02-f thread panicked".to_string())??;
    let full_out = h_full
        .join()
        .map_err(|_| "v02-full thread panicked".to_string())??;
    if full_out != f_out {
        return Err(format!(
            "Layer F `{}` output diverged from full 9-module assembly (F={} bytes, full={} bytes)",
            approved.config,
            f_out.len(),
            full_out.len()
        ));
    }
    Ok(V02Report {
        graph,
        full_parity_matched: true,
        empty_roles_rows: empty_rows,
        with_roles_rows: with_rows,
        with_roles_count: role_count,
        illegal_rc,
        elapsed_secs: start.elapsed().as_secs_f64(),
    })
}

#[derive(Debug, Clone)]
struct ParsedTreeRow {
    idx: usize,
    parent: i64,
    sid: i64,
    oid: i64,
    start: usize,
    end: usize,
    kind: String,
    role: String,
    first_child: i64,
    next_sibling: i64,
    text: String,
}

#[derive(Debug, Clone)]
struct ParsedTreeProject {
    bytes: usize,
    rows: usize,
    bases: Vec<usize>,
    roots: Vec<usize>,
    mods: Vec<String>,
    row_list: Vec<ParsedTreeRow>,
}

fn parse_csv_usize(s: &str) -> Result<Vec<usize>, String> {
    if s.is_empty() {
        return Ok(Vec::new());
    }
    s.split(',')
        .map(|p| {
            p.parse::<usize>()
                .map_err(|e| format!("parse usize `{p}`: {e}"))
        })
        .collect()
}

fn parse_tree_output(
    out: &str,
) -> Result<
    (
        String,
        BTreeMap<String, String>,
        BTreeMap<String, ParsedTreeProject>,
    ),
    String,
> {
    let mut tmeta = String::new();
    let mut headers: BTreeMap<String, String> = BTreeMap::new();
    let mut projects: BTreeMap<String, ParsedTreeProject> = BTreeMap::new();
    let mut cur_proj: Option<String> = None;

    for line in out.lines() {
        if line.starts_with("TMETA ") {
            tmeta = line.to_string();
        } else if line.starts_with("SINGLE ")
            || line.starts_with("PAIR_AB ")
            || line.starts_with("PAIR_AB2 ")
            || line.starts_with("PAIR_BA ")
            || line.starts_with("BAD ")
        {
            let tag = line.split_whitespace().next().unwrap().to_string();
            headers.insert(tag, line.to_string());
        } else if let Some(rest) = line.strip_prefix("PROJECT ") {
            let parts: Vec<&str> = rest.split_whitespace().collect();
            if parts.len() < 6 {
                return Err(format!("malformed PROJECT line: {line}"));
            }
            let name = parts[0].to_string();
            let bytes = parts[1]
                .strip_prefix("bytes=")
                .ok_or("PROJECT bytes=")?
                .parse::<usize>()
                .map_err(|e| format!("bytes: {e}"))?;
            let rows = parts[2]
                .strip_prefix("rows=")
                .ok_or("PROJECT rows=")?
                .parse::<usize>()
                .map_err(|e| format!("rows: {e}"))?;
            let bases_s = parts[3]
                .strip_prefix("bases=[")
                .and_then(|s| s.strip_suffix(']'))
                .ok_or("PROJECT bases=")?;
            let roots_s = parts[4]
                .strip_prefix("roots=[")
                .and_then(|s| s.strip_suffix(']'))
                .ok_or("PROJECT roots=")?;
            let mods_s = parts[5]
                .strip_prefix("mods=[")
                .and_then(|s| s.strip_suffix(']'))
                .ok_or("PROJECT mods=")?;
            let mods = if mods_s.is_empty() {
                Vec::new()
            } else {
                mods_s.split(',').map(|s| s.to_string()).collect()
            };
            projects.insert(
                name.clone(),
                ParsedTreeProject {
                    bytes,
                    rows,
                    bases: parse_csv_usize(bases_s)?,
                    roots: parse_csv_usize(roots_s)?,
                    mods,
                    row_list: Vec::new(),
                },
            );
            cur_proj = Some(name);
        } else if let Some(rest) = line.strip_prefix("ROW ") {
            let Some(proj_name) = &cur_proj else {
                return Err(format!("ROW outside PROJECT: {line}"));
            };
            let (head, tail) = rest
                .split_once(" text=<<")
                .ok_or_else(|| format!("ROW missing text=<<: {line}"))?;
            let text = tail
                .strip_suffix(">>")
                .ok_or_else(|| format!("ROW missing >>: {line}"))?
                .to_string();
            let parts: Vec<&str> = head.split_whitespace().collect();
            if parts.len() != 11 {
                return Err(format!(
                    "ROW unexpected field count ({}): {line}",
                    parts.len()
                ));
            }
            let idx: usize = parts[0].parse().map_err(|e| format!("row idx: {e}"))?;
            let parent: i64 = parts[1]
                .strip_prefix("p=")
                .ok_or("p=")?
                .parse()
                .map_err(|e| format!("p: {e}"))?;
            let sid: i64 = parts[2]
                .strip_prefix("sid=")
                .ok_or("sid=")?
                .parse()
                .map_err(|e| format!("sid: {e}"))?;
            let oid: i64 = parts[3]
                .strip_prefix("oid=")
                .ok_or("oid=")?
                .parse()
                .map_err(|e| format!("oid: {e}"))?;
            let (st_s, en_s) = parts[4]
                .strip_prefix("span=")
                .ok_or("span=")?
                .split_once("..")
                .ok_or("span ..")?;
            let start: usize = st_s.parse().map_err(|e| format!("start: {e}"))?;
            let end: usize = en_s.parse().map_err(|e| format!("end: {e}"))?;
            let kind = parts[7].strip_prefix("kind=").ok_or("kind=")?.to_string();
            let role = parts[8].strip_prefix("role=").ok_or("role=")?.to_string();
            let first_child: i64 = parts[9]
                .strip_prefix("first=")
                .ok_or("first=")?
                .parse()
                .map_err(|e| format!("first: {e}"))?;
            let next_sibling: i64 = parts[10]
                .strip_prefix("next=")
                .ok_or("next=")?
                .parse()
                .map_err(|e| format!("next: {e}"))?;
            projects
                .get_mut(proj_name)
                .unwrap()
                .row_list
                .push(ParsedTreeRow {
                    idx,
                    parent,
                    sid,
                    oid,
                    start,
                    end,
                    kind,
                    role,
                    first_child,
                    next_sibling,
                    text,
                });
        }
    }
    Ok((tmeta, headers, projects))
}

fn verify_child_index_invariants(
    label: &str,
    proj: &ParsedTreeProject,
    concat_src: &str,
) -> Result<(), String> {
    if proj.bytes != concat_src.len() {
        return Err(format!(
            "{label}: project byte len {} != expected {}",
            proj.bytes,
            concat_src.len()
        ));
    }
    if proj.rows != proj.row_list.len() {
        return Err(format!(
            "{label}: project row count {} != parsed rows {}",
            proj.rows,
            proj.row_list.len()
        ));
    }
    // Check every row's spelling matches exact UTF-8 byte slice of concatenated source
    // and check parent -> children linked list matches preorder order.
    let mut expected_children: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for r in &proj.row_list {
        let slice = concat_src.get(r.start..r.end).ok_or_else(|| {
            format!(
                "{label}: row {} span {}..{} is not valid UTF-8 boundary in len {}",
                r.idx,
                r.start,
                r.end,
                concat_src.len()
            )
        })?;
        if r.text != slice {
            return Err(format!(
                "{label}: row {} spelling {:?} != source slice {:?}",
                r.idx, r.text, slice
            ));
        }
        if r.parent >= 0 {
            let p = r.parent as usize;
            if p >= r.idx {
                return Err(format!(
                    "{label}: non-preorder parent {} for row {}",
                    p, r.idx
                ));
            }
            if proj.row_list[p].sid != r.sid {
                return Err(format!(
                    "{label}: cross-source parent {} (sid={}) -> {} (sid={})",
                    p, proj.row_list[p].sid, r.idx, r.sid
                ));
            }
            expected_children.entry(p).or_default().push(r.idx);
        }
    }
    for r in &proj.row_list {
        let mut observed = Vec::new();
        let mut cur = r.first_child;
        let mut guard = 0usize;
        while cur >= 0 {
            let c = cur as usize;
            observed.push(c);
            cur = proj.row_list[c].next_sibling;
            guard += 1;
            if guard > proj.rows {
                return Err(format!("{label}: sibling cycle at row {}", r.idx));
            }
        }
        let want = expected_children.get(&r.idx).cloned().unwrap_or_default();
        if observed != want {
            return Err(format!(
                "{label}: row {} child chain {:?} != expected {:?}",
                r.idx, observed, want
            ));
        }
    }
    Ok(())
}

fn assert_tree_graph(graph: &LayerGraphSummary) -> Result<(), String> {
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

fn assert_tree_output(
    spec: &ConfigSpec,
    out: &str,
) -> Result<(usize, usize, usize, usize, i64), String> {
    let (tmeta, headers, projects) = parse_tree_output(out)?;
    for piece in [
        "id=generated-auto-av",
        "cv=2",
        "rbase=2097152",
        &format!("rules={}", spec.n_rules),
        "r0=program",
        &format!("roles={}", spec.n_domain_roles),
        "r0_role_id=-1",
        &format!("domain_hash={}", spec.domain_map_hash),
    ] {
        if !tmeta.contains(piece) {
            return Err(format!(
                "Layer T `{}` TMETA missing `{piece}` in `{tmeta}`",
                spec.config
            ));
        }
    }

    // 1. SINGLE
    let s_hdr = headers.get("SINGLE").ok_or("missing SINGLE header")?;
    for piece in [
        "index=true",
        "role_rows=0",
        "mod_find=0",
        "mod_miss=-1",
        "root_is_prog=true",
        "root_empty_role=true",
        "name_is_role=true",
        "name_text=solo",
    ] {
        if !s_hdr.contains(piece) {
            return Err(format!("SINGLE missing `{piece}` in `{s_hdr}`"));
        }
    }
    let single = projects.get("SINGLE").ok_or("missing SINGLE project")?;
    if single.bases != vec![0]
        || single.roots != vec![0]
        || single.mods != vec!["solo_pkg.main:solo_pkg"]
    {
        return Err(format!("SINGLE metadata mismatch: {single:?}"));
    }
    verify_child_index_invariants("T/SINGLE", single, spec.tree_single)?;
    if !single.row_list.iter().any(|r| r.text == "\"汉字_α\"") {
        return Err("SINGLE missing multibyte UTF-8 literal spelling `\"汉字_α\"`".into());
    }

    // 2. PAIR_AB (file A + file B with multibyte UTF-8)
    let ab_hdr = headers.get("PAIR_AB").ok_or("missing PAIR_AB header")?;
    if !ab_hdr.contains("index=true") {
        return Err(format!("PAIR_AB index failed: {ab_hdr}"));
    }
    let ab = projects.get("PAIR_AB").ok_or("missing PAIR_AB project")?;
    let ab_concat = format!("{}{}", spec.tree_file_a, spec.tree_file_b);
    if ab.bases != vec![0, spec.tree_file_a.len()] {
        return Err(format!(
            "PAIR_AB bases {:?} != [0, {}]",
            ab.bases,
            spec.tree_file_a.len()
        ));
    }
    if ab.roots.len() != 2 || ab.roots[0] != 0 || ab.roots[1] == 0 {
        return Err(format!("PAIR_AB roots invalid: {:?}", ab.roots));
    }
    if ab.mods != vec!["pkg_a.alpha:pkg_a", "pkg_b.beta:pkg_b"] {
        return Err(format!("PAIR_AB module packages mismatch: {:?}", ab.mods));
    }
    verify_child_index_invariants("T/PAIR_AB", ab, &ab_concat)?;
    let r_a_root = &ab.row_list[ab.roots[0]];
    let r_b_root = &ab.row_list[ab.roots[1]];
    if r_a_root.parent != -1 || r_a_root.sid != 0 || r_a_root.oid != 10 {
        return Err(format!("PAIR_AB root0 wrong identity: {r_a_root:?}"));
    }
    if r_b_root.parent != -1 || r_b_root.sid != 1 || r_b_root.oid != 20 {
        return Err(format!("PAIR_AB root1 wrong identity: {r_b_root:?}"));
    }
    if !ab
        .row_list
        .iter()
        .any(|r| r.sid == 0 && r.role == "name" && r.text == "alpha")
        || !ab
            .row_list
            .iter()
            .any(|r| r.sid == 0 && r.text == "\"中文_α\"")
        || !ab
            .row_list
            .iter()
            .any(|r| r.sid == 1 && r.role == "name" && r.text == "beta")
        || !ab
            .row_list
            .iter()
            .any(|r| r.sid == 1 && r.text == "\"π_β\"")
    {
        return Err("PAIR_AB missing expected ident or UTF-8 string spellings".into());
    }

    // 3. PAIR_AB2 (file A unchanged via copy_unchanged_module, file B modified -> B2)
    let ab2_hdr = headers.get("PAIR_AB2").ok_or("missing PAIR_AB2 header")?;
    if !ab2_hdr.contains("copied=true") || !ab2_hdr.contains("index=true") {
        return Err(format!("PAIR_AB2 header failed: {ab2_hdr}"));
    }
    let ab2 = projects.get("PAIR_AB2").ok_or("missing PAIR_AB2 project")?;
    let ab2_concat = format!("{}{}", spec.tree_file_a, spec.tree_file_b2);
    if ab2.bases != vec![0, spec.tree_file_a.len()]
        || ab2.roots[0] != 0
        || ab2.roots[1] != ab.roots[1]
    {
        return Err(format!(
            "PAIR_AB2 bases/roots drifted on unchanged file A: bases={:?} roots={:?}",
            ab2.bases, ab2.roots
        ));
    }
    verify_child_index_invariants("T/PAIR_AB2", ab2, &ab2_concat)?;
    // Verify file A rows are byte-for-byte identical between PAIR_AB and PAIR_AB2
    for idx in 0..ab.roots[1] {
        let ra = &ab.row_list[idx];
        let rb = &ab2.row_list[idx];
        if ra.parent != rb.parent
            || ra.sid != rb.sid
            || ra.oid != rb.oid
            || ra.start != rb.start
            || ra.end != rb.end
            || ra.kind != rb.kind
            || ra.role != rb.role
            || ra.first_child != rb.first_child
            || ra.next_sibling != rb.next_sibling
            || ra.text != rb.text
        {
            return Err(format!("PAIR_AB2 mutated unchanged file A at row {idx}"));
        }
    }
    if !ab2
        .row_list
        .iter()
        .any(|r| r.sid == 1 && r.oid == 21 && r.role == "name" && r.text == "gamma")
        || !ab2.row_list.iter().any(|r| r.sid == 1 && r.text == "7")
        || !ab2.row_list.iter().any(|r| r.sid == 1 && r.text == "8")
    {
        return Err("PAIR_AB2 missing updated file B2 tokens (`gamma`, `7`, `8`)".into());
    }

    // 4. PAIR_BA (swapped order: B is id=0, A is id=1)
    let ba_hdr = headers.get("PAIR_BA").ok_or("missing PAIR_BA header")?;
    if !ba_hdr.contains("index=true") {
        return Err(format!("PAIR_BA index failed: {ba_hdr}"));
    }
    let ba = projects.get("PAIR_BA").ok_or("missing PAIR_BA project")?;
    let ba_concat = format!("{}{}", spec.tree_file_b, spec.tree_file_a);
    let rows_a = ab.roots[1];
    let rows_b = ab.rows - ab.roots[1];
    if ba.bases != vec![0, spec.tree_file_b.len()] {
        return Err(format!(
            "PAIR_BA bases {:?} != [0, {}]",
            ba.bases,
            spec.tree_file_b.len()
        ));
    }
    if ba.roots != vec![0, rows_b] || ba.rows != rows_a + rows_b {
        return Err(format!(
            "PAIR_BA roots/rows mismatch: roots={:?} rows={} (expected [0, {rows_b}], total {})",
            ba.roots,
            ba.rows,
            rows_a + rows_b
        ));
    }
    verify_child_index_invariants("T/PAIR_BA", ba, &ba_concat)?;
    if ba.row_list[0].sid != 0
        || ba.row_list[0].oid != 20
        || ba.row_list[rows_b].sid != 1
        || ba.row_list[rows_b].oid != 10
    {
        return Err("PAIR_BA swapped root source_id/origin_of mismatch".into());
    }
    if !ba
        .row_list
        .iter()
        .any(|r| r.sid == 0 && r.role == "name" && r.text == "beta")
        || !ba
            .row_list
            .iter()
            .any(|r| r.sid == 0 && r.text == "\"π_β\"")
        || !ba
            .row_list
            .iter()
            .any(|r| r.sid == 1 && r.role == "name" && r.text == "alpha")
        || !ba
            .row_list
            .iter()
            .any(|r| r.sid == 1 && r.text == "\"中文_α\"")
    {
        return Err("PAIR_BA missing swapped ident or UTF-8 string spellings".into());
    }

    // 5. BAD (must return -7, 0 rows, build_child_index == false)
    let bad_hdr = headers.get("BAD").ok_or("missing BAD header")?;
    if !bad_hdr.contains("rc=-7") || !bad_hdr.contains("rows=0") || !bad_hdr.contains("index=false")
    {
        return Err(format!("BAD input failed refusal invariants: {bad_hdr}"));
    }

    Ok((single.rows, ab.rows, ab2.rows, ba.rows, -7))
}

pub fn run_v03_standalone(
    approved: &ApprovedClosure,
) -> Result<(LayerGraphSummary, String, (usize, usize, usize, usize, i64)), String> {
    let spec = config_spec(&approved.config)?;
    let driver = render_tree_driver(spec)?;
    let t_files = select_modules_in_memory(approved, &TREE_CLOSURE_MODULES)?;
    let (graph, out) = bind_compile_and_exec(
        &format!("v03-t-{}", approved.config),
        "T",
        &t_files,
        &driver,
        &TREE_STD_DEPS,
    )?;
    assert_tree_graph(&graph)?;
    let counts = assert_tree_output(spec, &out)?;
    Ok((graph, out, counts))
}

pub fn run_v03_full_parity(approved: &ApprovedClosure, t_output: &str) -> Result<(), String> {
    let spec = config_spec(&approved.config)?;
    let driver = render_tree_driver(spec)?;
    let full_files = select_modules_in_memory(approved, &ASSEMBLED_CLOSURE_FILES)?;
    let (_full_graph, full_out) = bind_compile_and_exec(
        &format!("v03-full-{}", approved.config),
        "FULL",
        &full_files,
        &driver,
        &TREE_STD_DEPS,
    )?;
    if full_out != t_output {
        return Err(format!(
            "Layer T `{}` output diverged from full 9-module assembly (T={} bytes, full={} bytes)",
            approved.config,
            t_output.len(),
            full_out.len()
        ));
    }
    Ok(())
}

pub fn run_v03(approved: &ApprovedClosure) -> Result<V03Report, String> {
    let start = Instant::now();
    let approved_t = approved.clone();
    let approved_full = approved.clone();
    let h_t = std::thread::Builder::new()
        .name(format!("v03-t-{}", approved.config))
        .stack_size(32 * 1024 * 1024)
        .spawn(move || run_v03_standalone(&approved_t))
        .map_err(|e| format!("spawn v03-t: {e}"))?;
    let h_full = std::thread::Builder::new()
        .name(format!("v03-full-{}", approved.config))
        .stack_size(32 * 1024 * 1024)
        .spawn(move || {
            let spec = config_spec(&approved_full.config)?;
            let driver = render_tree_driver(spec)?;
            let full_files = select_modules_in_memory(&approved_full, &ASSEMBLED_CLOSURE_FILES)?;
            let (_g, full_out) = bind_compile_and_exec(
                &format!("v03-full-{}", approved_full.config),
                "FULL",
                &full_files,
                &driver,
                &TREE_STD_DEPS,
            )?;
            Ok::<String, String>(full_out)
        })
        .map_err(|e| format!("spawn v03-full: {e}"))?;
    let (graph, t_out, (single_rows, ab_rows, ab2_rows, ba_rows, bad_rc)) = h_t
        .join()
        .map_err(|_| "v03-t thread panicked".to_string())??;
    let full_out = h_full
        .join()
        .map_err(|_| "v03-full thread panicked".to_string())??;
    if full_out != t_out {
        return Err(format!(
            "Layer T `{}` output diverged from full 9-module assembly (T={} bytes, full={} bytes)",
            approved.config,
            t_out.len(),
            full_out.len()
        ));
    }
    Ok(V03Report {
        graph,
        full_parity_matched: true,
        single_rows,
        pair_ab_rows: ab_rows,
        pair_ab2_rows: ab2_rows,
        pair_ba_rows: ba_rows,
        bad_rc,
        elapsed_secs: start.elapsed().as_secs_f64(),
    })
}

fn expect_bind_reject(
    case: &str,
    app_files: &[(String, String)],
    driver: &str,
    std_ids: &[&str],
    expect_caller: &str,
    expect_target: &str,
) -> Result<NegativeResult, String> {
    let (std_inputs, needs_in) = select_explicit_std_inputs(std_ids)?;
    let inputs = build_package_inputs(app_files, driver, std_inputs)?;
    let caps = default_caps(needs_in);
    match bind_packages_auto(&inputs, "app::main", &caps, BUDGET) {
        Ok(_) => Err(format!(
            "V-04 `{case}` unexpectedly passed bind_packages_auto"
        )),
        Err(d) => {
            let detail = format!(
                "{}: {} {}",
                d.module, d.diagnostic.code, d.diagnostic.message
            );
            if !d.module.contains(expect_caller) {
                return Err(format!(
                    "V-04 `{case}` did not pinpoint caller `{expect_caller}`: {detail}"
                ));
            }
            if !d.diagnostic.message.contains(expect_target)
                && !d.diagnostic.code.contains(expect_target)
            {
                return Err(format!(
                    "V-04 `{case}` did not pinpoint target `{expect_target}`: {detail}"
                ));
            }
            Ok(NegativeResult {
                case: case.to_string(),
                stage: "binder",
                caller: d.module,
                target: expect_target.to_string(),
                detail,
            })
        }
    }
}

/// V-04 part 1: drop one required module in F and T and pinpoint caller + target.
pub fn run_v04_drop_required_modules(
    approved: &ApprovedClosure,
) -> Result<Vec<NegativeResult>, String> {
    let spec = config_spec(&approved.config)?;
    let f_driver = render_frontend_driver(spec)?;
    let t_driver = render_tree_driver(spec)?;
    let mut negatives = Vec::with_capacity(3);

    let mut f_no_parser = select_modules_in_memory(approved, &FRONTEND_CLOSURE_MODULES)?;
    f_no_parser.retain(|(n, _)| n != "aace_gen_parser.at");
    negatives.push(expect_bind_reject(
        "f_drop_aace_gen_parser",
        &f_no_parser,
        &f_driver,
        &[],
        "app::aace_gen_ast",
        "aace_gen_parser",
    )?);

    let mut f_no_paged = select_modules_in_memory(approved, &FRONTEND_CLOSURE_MODULES)?;
    f_no_paged.retain(|(n, _)| n != "paged.at");
    negatives.push(expect_bind_reject(
        "f_drop_paged",
        &f_no_paged,
        &f_driver,
        &[],
        "app::",
        "paged",
    )?);

    let mut t_no_fe = select_modules_in_memory(approved, &TREE_CLOSURE_MODULES)?;
    t_no_fe.retain(|(n, _)| n != "semantic_frontend.at");
    negatives.push(expect_bind_reject(
        "t_drop_semantic_frontend",
        &t_no_fe,
        &t_driver,
        &TREE_STD_DEPS,
        "app::semantic_tree",
        "semantic_frontend",
    )?);

    Ok(negatives)
}

/// V-04 part 2: hide a used public symbol in F and T and pinpoint caller + symbol.
pub fn run_v04_hide_used_symbols(
    approved: &ApprovedClosure,
) -> Result<Vec<NegativeResult>, String> {
    let spec = config_spec(&approved.config)?;
    let f_driver = render_frontend_driver(spec)?;
    let t_driver = render_tree_driver(spec)?;
    let mut negatives = Vec::with_capacity(2);

    let mut f_hidden = select_modules_in_memory(approved, &FRONTEND_CLOSURE_MODULES)?;
    let mut patched = false;
    for (name, src) in &mut f_hidden {
        if name == "aace_gen_ast.at" {
            let needle = "pub fn parse_cst_for_semantics(";
            if src.contains(needle) {
                *src = src.replacen(needle, "fn parse_cst_for_semantics(", 1);
                patched = true;
            }
        }
    }
    if !patched {
        return Err("could not locate `pub fn parse_cst_for_semantics(` in aace_gen_ast.at".into());
    }
    negatives.push(expect_bind_reject(
        "f_hide_parse_cst_for_semantics",
        &f_hidden,
        &f_driver,
        &[],
        "app::semantic_frontend",
        "parse_cst_for_semantics",
    )?);

    let mut t_hidden = select_modules_in_memory(approved, &TREE_CLOSURE_MODULES)?;
    let mut patched_t = false;
    for (name, src) in &mut t_hidden {
        if name == "semantic_frontend.at" {
            let needle = "pub fn frontend_parse_semantic_source(";
            if src.contains(needle) {
                *src = src.replacen(needle, "fn frontend_parse_semantic_source(", 1);
                patched_t = true;
            }
        }
    }
    if !patched_t {
        return Err("could not locate `pub fn frontend_parse_semantic_source(`".into());
    }
    negatives.push(expect_bind_reject(
        "t_hide_frontend_parse_semantic_source",
        &t_hidden,
        &t_driver,
        &TREE_STD_DEPS,
        "app::semantic_tree",
        "frontend_parse_semantic_source",
    )?);

    Ok(negatives)
}

/// V-04 part 3: insert reverse import `semantic_frontend -> semantic_tree` in
/// F and T, and omit required external std dependencies (`std.bytes`, `std.text`).
pub fn run_v04_reverse_and_external_deps(
    approved: &ApprovedClosure,
) -> Result<Vec<NegativeResult>, String> {
    let spec = config_spec(&approved.config)?;
    let f_driver = render_frontend_driver(spec)?;
    let t_driver = render_tree_driver(spec)?;
    let mut negatives = Vec::with_capacity(6);

    // Reverse import in F
    let mut f_rev = select_modules_in_memory(approved, &FRONTEND_CLOSURE_MODULES)?;
    for (name, src) in &mut f_rev {
        if name == "semantic_frontend.at" {
            *src = format!("use app.semantic_tree.row_count\n{src}");
        }
    }
    match check_layer_direction_rules("F", &f_rev, &[]) {
        Ok(()) => return Err("V-04 F reverse import was not caught by direction check".into()),
        Err((caller, target, detail)) => negatives.push(NegativeResult {
            case: "f_reverse_import_dep_check".to_string(),
            stage: "dep-check",
            caller,
            target,
            detail,
        }),
    }
    negatives.push(expect_bind_reject(
        "f_reverse_import_binder",
        &f_rev,
        &f_driver,
        &[],
        "app::semantic_frontend",
        "semantic_tree",
    )?);

    // Reverse import in T
    let mut t_rev = select_modules_in_memory(approved, &TREE_CLOSURE_MODULES)?;
    for (name, src) in &mut t_rev {
        if name == "semantic_frontend.at" {
            *src = format!("use app.semantic_tree.row_count\n{src}");
        }
    }
    match check_layer_direction_rules("T", &t_rev, &TREE_STD_DEPS) {
        Ok(()) => return Err("V-04 T reverse import was not caught by direction check".into()),
        Err((caller, target, detail)) => negatives.push(NegativeResult {
            case: "t_reverse_import_dep_check".to_string(),
            stage: "dep-check",
            caller,
            target,
            detail,
        }),
    }
    let (std_t, needs_in_t) = select_explicit_std_inputs(&TREE_STD_DEPS)?;
    let t_rev_inputs = build_package_inputs(&t_rev, &t_driver, std_t)?;
    let caps_t = default_caps(needs_in_t);
    match bind_packages_auto(&t_rev_inputs, "app::main", &caps_t, BUDGET) {
        Err(d) => negatives.push(NegativeResult {
            case: "t_reverse_import_binder".to_string(),
            stage: "binder",
            caller: d.module.clone(),
            target: "app::semantic_tree".to_string(),
            detail: format!(
                "{}: {} {}",
                d.module, d.diagnostic.code, d.diagnostic.message
            ),
        }),
        Ok(bound) => {
            let g = summarize_bound_graph("T-rev", &bound);
            let fe_imp = g
                .module_import_edges
                .get("app::semantic_frontend")
                .cloned()
                .unwrap_or_default();
            if !fe_imp.iter().any(|u| u == "app::semantic_tree") {
                return Err(
                    "V-04 T reverse import neither failed binder nor surfaced in bound imports"
                        .into(),
                );
            }
            negatives.push(NegativeResult {
                case: "t_reverse_import_binder_graph".to_string(),
                stage: "binder-graph",
                caller: "app::semantic_frontend".to_string(),
                target: "app::semantic_tree".to_string(),
                detail: format!("binder graph recorded forbidden edge app::semantic_frontend -> app::semantic_tree (imports={fe_imp:?})"),
            });
        }
    }

    // Omit std.bytes alone and std.text alone
    let t_clean = select_modules_in_memory(approved, &TREE_CLOSURE_MODULES)?;
    negatives.push(expect_bind_reject(
        "t_omit_std_bytes",
        &t_clean,
        &t_driver,
        &["text"],
        "app::semantic_tree",
        "bytes",
    )?);
    negatives.push(expect_bind_reject(
        "t_omit_std_text",
        &t_clean,
        &t_driver,
        &["bytes"],
        "app::semantic_tree",
        "text",
    )?);

    Ok(negatives)
}

/// V-04 part 4: verify F, T, and full 9-module closure recover cleanly after
/// restoring the unmodified approved in-memory closure.
pub fn run_v04_restore_after_faults(
    approved: &ApprovedClosure,
    verify_exec: bool,
) -> Result<(bool, bool, bool), String> {
    let spec = config_spec(&approved.config)?;
    let f_driver = render_frontend_driver(spec)?;
    let t_driver = render_tree_driver(spec)?;

    if verify_exec {
        let (_, f_out, _) = run_v02_standalone(approved)?;
        let (_, t_out, _) = run_v03_standalone(approved)?;
        run_v03_full_parity(approved, &t_out)?;
        return Ok((!f_out.is_empty(), !t_out.is_empty(), true));
    }

    let f_files = select_modules_in_memory(approved, &FRONTEND_CLOSURE_MODULES)?;
    let f_inputs = build_package_inputs(&f_files, &f_driver, Vec::new())?;
    let f_caps = default_caps(false);
    let f_bound = bind_packages_auto(&f_inputs, "app::main", &f_caps, BUDGET).map_err(|d| {
        format!(
            "restored F bind failed: {} {}",
            d.module, d.diagnostic.message
        )
    })?;
    assert_frontend_graph(&summarize_bound_graph("F", &f_bound))?;

    let t_files = select_modules_in_memory(approved, &TREE_CLOSURE_MODULES)?;
    let (t_std, t_needs_in) = select_explicit_std_inputs(&TREE_STD_DEPS)?;
    let t_inputs = build_package_inputs(&t_files, &t_driver, t_std)?;
    let t_caps = default_caps(t_needs_in);
    let t_bound = bind_packages_auto(&t_inputs, "app::main", &t_caps, BUDGET).map_err(|d| {
        format!(
            "restored T bind failed: {} {}",
            d.module, d.diagnostic.message
        )
    })?;
    assert_tree_graph(&summarize_bound_graph("T", &t_bound))?;

    let full_files = select_modules_in_memory(approved, &ASSEMBLED_CLOSURE_FILES)?;
    let (full_std, full_needs_in) = select_explicit_std_inputs(&TREE_STD_DEPS)?;
    let full_inputs = build_package_inputs(&full_files, &t_driver, full_std)?;
    let full_caps = default_caps(full_needs_in);
    bind_packages_auto(&full_inputs, "app::main", &full_caps, BUDGET).map_err(|d| {
        format!(
            "restored full closure bind failed: {} {}",
            d.module, d.diagnostic.message
        )
    })?;
    Ok((true, true, true))
}

/// V-04 full runner (used by the CLI example): runs all 4 fault categories +
/// restore verification.
pub fn run_v04(approved: &ApprovedClosure, verify_restore_exec: bool) -> Result<V04Report, String> {
    let start = Instant::now();
    let mut negatives = Vec::with_capacity(11);
    negatives.extend(run_v04_drop_required_modules(approved)?);
    negatives.extend(run_v04_hide_used_symbols(approved)?);
    negatives.extend(run_v04_reverse_and_external_deps(approved)?);
    let (restored_f_ok, restored_t_ok, full_closure_ok) =
        run_v04_restore_after_faults(approved, verify_restore_exec)?;

    Ok(V04Report {
        negatives,
        restored_f_ok,
        restored_t_ok,
        full_closure_ok,
        elapsed_secs: start.elapsed().as_secs_f64(),
    })
}

pub fn graph_to_json(g: &LayerGraphSummary) -> JsonValue {
    json!({
        "layer": g.layer,
        "app_units": g.app_units,
        "std_units": g.std_units,
        "module_import_edges": g.module_import_edges,
        "direct_call_edges": g.direct_call_edges,
        "reachable_symbol_count": g.reachable_symbols.len(),
        "reachable_symbols": g.reachable_symbols,
    })
}
