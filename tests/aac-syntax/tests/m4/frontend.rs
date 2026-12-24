//! PLAN-1423: M4 generated AACE frontend module assembly, explicit routing,
//! 32-entry facade audit, cross-page boundary conversion (256 <-> 32768),
//! contract/layout refusal controls, and shared `semantic_tree` + `binding` parity.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::rc::Rc;

use ace_aac_syntax_conformance::{product_from_files, scratch, BUDGET, PAGED_SOURCE};
use ace_av_core::contract::{ExecOutcome, Value};
use ace_av_core::ExecLimits;
use ace_core::source::adapter::{emit_resolved_packages_parts_profile, RUNTIME_TEXT_CAPABILITY};
use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{bind_packages_auto, PackageModuleInput, PACKAGES_CAPABILITY};
use ace_core::source::resolve::resolve_with;
use ace_core::source::typecheck::typecheck_with;
use ace_core::source::SourceProfile;
use ace_core::verify::verify_auto_language;
use ace_syntax_grammar::compile_profile;
use ace_syntax_runtime::lexer::CompiledScanner;
use ace_syntax_runtime::parse::parse_snapshot;
use ace_syntax_runtime::program::Budget as SyntaxBudget;
use ace_syntax_runtime::snapshot::{PageStore, Snapshot};
use auto_test_case::sha256::{hex as sha256_hex, sha256};
use serde_json::Value as JsonValue;

use super::corpus::{
    compare_frontends, CheckKey, DiagnosticEntry, ExecutionIdentity, ExecutionStatus,
    FrontendExecutor, FrontendObservation, ParseStage,
};

const GENERATED_FILES: [&str; 5] = [
    "aace_frontend_rt.at",
    "aace_gen_kinds.at",
    "aace_gen_lexer.at",
    "aace_gen_parser.at",
    "aace_gen_ast.at",
];

const SEMANTIC_FRONTEND_HW: &str = include_str!("../../../../aac/semantics/semantic_frontend.at");
const SEMANTIC_FRONTEND_GEN: &str = include_str!("../../aace_generated_frontend.at");
const SEMANTIC_TREE: &str = include_str!("../../../../aac/semantics/semantic_tree.at");
const BINDING_AT: &str = include_str!("../../../../aac/semantics/binding.at");
const AUTO_SOURCE_GRAMMAR: &str = include_str!("../../../../grammars/auto-source.at");
const PIN_MANIFEST_RAW: &str = include_str!("../../fixtures/aace-frontend/scalar/manifest.json");

const V02_VALID_SRC: &str = "fn main() int { return 2 + 3 * 4 }";
const V02_BROKEN_SRC: &str = "fn main() int { return 2 + 3 * 4";

const FACADE_32: [&str; 32] = [
    "parse_cst",
    "parse_cst_for_semantics",
    "project_ast",
    "project_format_text",
    "assert_lossless",
    "has_error_nodes",
    "ast_stride",
    "ast_parent",
    "ast_field",
    "ast_kind",
    "ast_flags",
    "ast_start",
    "ast_end",
    "ast_source",
    "ast_origin",
    "ast_expected",
    "ast_decl",
    "ast_kind_name",
    "ast_kind_name_len",
    "ast_kind_is",
    "find_ast_kind",
    "field_name",
    "field_name_len",
    "field_name_is",
    "n_rules",
    "rule_kind",
    "rule_name",
    "str_to_bytes",
    "join_rows",
    "flag_generated",
    "format_text_flag",
    "identifier",
];

/// Expected arity differences (handwritten includes runtime `pg`/`mode`/`firsts`/`nullable`
/// parameters that AOT-generated tables omit). `project_format_text` matches at 3 args in v2.
const EXPECTED_ARITY_DIFFS: [(&str, usize, usize); 11] = [
    ("parse_cst", 9, 7),
    ("parse_cst_for_semantics", 12, 8),
    ("ast_kind_name", 2, 1),
    ("ast_kind_name_len", 2, 1),
    ("ast_kind_is", 3, 2),
    ("find_ast_kind", 2, 1),
    ("field_name", 2, 1),
    ("field_name_len", 2, 1),
    ("field_name_is", 3, 2),
    ("n_rules", 1, 0),
    ("rule_name", 2, 1),
];

fn run_on_big_stack<F: FnOnce() + Send + 'static>(f: F) {
    let handle = std::thread::Builder::new()
        .name("m4-1423-stack".into())
        .stack_size(32 * 1024 * 1024)
        .spawn(f)
        .expect("spawn big-stack test thread");
    handle.join().expect("big-stack test thread panicked");
}

fn pin_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("fixtures/aace-frontend/scalar")
}

fn load_pinned_generated() -> (JsonValue, Vec<(String, String)>) {
    let manifest: JsonValue =
        serde_json::from_str(PIN_MANIFEST_RAW).expect("parse pinned frontend manifest.json");
    assert_eq!(manifest["schema"], "m4-aace-frontend-pin/1");
    assert_eq!(manifest["contract_version"], 2);
    assert_eq!(manifest["codec_version"], 6);
    assert_eq!(manifest["profile"], "scalar");
    assert_eq!(manifest["internal_page_elems"], 256);
    assert_eq!(manifest["host_page_elems"], 32768);
    assert_eq!(manifest["max_source_bytes"], 524288);

    let actual_grammar_sha = sha256_hex(&sha256(AUTO_SOURCE_GRAMMAR.as_bytes()));
    assert_eq!(
        manifest["grammar_source_sha256"].as_str(),
        Some(actual_grammar_sha.as_str()),
        "pinned generated frontend is stale relative to grammars/auto-source.at"
    );

    let manifest_files = manifest["files"].as_array().expect("manifest files array");
    assert_eq!(
        manifest_files.len(),
        5,
        "must pin exactly 5 generated files"
    );

    let mut out = Vec::with_capacity(5);
    let dir = pin_dir();
    for expected in GENERATED_FILES {
        let entry = manifest_files
            .iter()
            .find(|v| v["name"].as_str() == Some(expected))
            .unwrap_or_else(|| panic!("missing manifest entry for {expected}"));
        let raw = std::fs::read(dir.join(expected))
            .unwrap_or_else(|e| panic!("read pinned {expected}: {e}"));
        assert_eq!(raw.len(), entry["bytes"].as_u64().unwrap() as usize);
        let actual_sha = sha256_hex(&sha256(&raw));
        assert_eq!(
            Some(actual_sha.as_str()),
            entry["sha256"].as_str(),
            "SHA-256 mismatch for pinned {expected}"
        );
        out.push((
            expected.to_string(),
            String::from_utf8(raw).expect("generated .at must be UTF-8"),
        ));
    }
    (manifest, out)
}

fn scan_pub_fns(files: &[(&str, &str)]) -> BTreeMap<String, (String, usize, String)> {
    let mut map = BTreeMap::new();
    for (fname, src) in files {
        for line in src.lines() {
            let Some(rest) = line.strip_prefix("pub fn ") else {
                continue;
            };
            let Some((name, after)) = rest.split_once('(') else {
                continue;
            };
            let Some((params, tail)) = after.split_once(')') else {
                continue;
            };
            let Some((ret, _)) = tail.split_once('{') else {
                continue;
            };
            let params_trim = params.trim();
            let arity = if params_trim.is_empty() {
                0
            } else {
                params_trim
                    .split(',')
                    .filter(|s| !s.trim().is_empty())
                    .count()
            };
            map.insert(
                name.trim().to_string(),
                (fname.to_string(), arity, ret.trim().to_string()),
            );
        }
    }
    map
}

fn generated_semantic_modules(
    gen_files: &[(String, String)],
    main_src: &str,
) -> Vec<(String, String)> {
    let mut files = vec![("paged.at".to_string(), PAGED_SOURCE.to_string())];
    for (name, src) in gen_files {
        files.push((name.clone(), src.clone()));
    }
    files.push((
        "semantic_frontend.at".to_string(),
        SEMANTIC_FRONTEND_GEN.to_string(),
    ));
    files.push(("semantic_tree.at".to_string(), SEMANTIC_TREE.to_string()));
    files.push(("main.at".to_string(), main_src.to_string()));
    files
}

fn handwritten_semantic_modules(main_src: &str) -> Vec<(String, String)> {
    let mut files = ace_aac_syntax_conformance::syntax_av_modules();
    // Match `run_case`: drop file-I/O modules on the in-memory AV lane.
    files.retain(|(name, _)| name != "paged_file.at" && name != "source_catalog.at");
    files.push((
        "semantic_frontend.at".to_string(),
        SEMANTIC_FRONTEND_HW.to_string(),
    ));
    files.push(("semantic_tree.at".to_string(), SEMANTIC_TREE.to_string()));
    files.push(("main.at".to_string(), main_src.to_string()));
    files
}

const EXPECTED_V02_SEMANTIC_TREE_DUMP: &str = "\
OK ID=<LANE> CV=2 RC=30 DIAG=0 ROWS=30
ROW -1  program 0 0 34 0 0
ROW 0  item 0 0 34 0 0
ROW 1  fn-item 0 0 34 0 0
ROW 2 kw fn 0 0 2 0 0
ROW 2  fn-tail 0 3 34 0 0
ROW 4 name ident 0 3 7 0 0
ROW 4  lparen 0 7 8 0 0
ROW 4  rparen 0 8 9 0 0
ROW 4 ty ret-ty 0 10 13 0 0
ROW 8 word int-kw 0 10 13 0 0
ROW 4 body block 0 14 34 0 0
ROW 10  lbrace 0 14 15 0 0
ROW 10  stmt 0 16 32 0 0
ROW 12  return-stmt 0 16 32 0 0
ROW 13 kw return 0 16 22 0 0
ROW 13 value expr 0 23 32 0 0
ROW 15  plus 0 23 32 0 0
ROW 16  unary-expr 0 23 24 0 0
ROW 17  int-literal 0 23 24 0 0
ROW 18 value int-lit 0 23 24 0 0
ROW 16  plus 0 25 26 0 0
ROW 16  star 0 27 32 0 0
ROW 21  unary-expr 0 27 28 0 0
ROW 22  int-literal 0 27 28 0 0
ROW 23 value int-lit 0 27 28 0 0
ROW 21  star 0 29 30 0 0
ROW 21  unary-expr 0 31 32 0 0
ROW 26  int-literal 0 31 32 0 0
ROW 27 value int-lit 0 31 32 0 0
ROW 10  rbrace 0 33 34 0 0
BAD ID=<LANE> CV=2 RC=-7 DIAG=4 ROWS=0
DIAG 2 0 32 2
";

fn exec_package_product_in_memory(
    tag: &str,
    product: &ace_source_query::modules::PackageProduct,
    max_slot_bytes: Option<usize>,
    platform_caps: &[&str],
) -> Result<String, String> {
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
    let mut limits = ExecLimits {
        max_steps: 2_000_000_000,
        wall: std::time::Duration::from_secs(60),
        ..ExecLimits::default()
    };
    if let Some(slot_bytes) = max_slot_bytes {
        limits.max_slot_bytes = slot_bytes;
    }
    let (out, _trace) = if platform_caps.is_empty() {
        ace_av_core::execute_program(&snap, &limits, &ace_av_core::CancelFlag::default())
    } else {
        let mut backend = ace_av_core::platform_io::CapturePlatformIo::default();
        let granted: Vec<String> = platform_caps.iter().map(|s| (*s).to_string()).collect();
        let (o, t, _) = ace_av_core::av::execute_program_platform(
            &snap,
            &limits,
            &ace_av_core::CancelFlag::default(),
            &granted,
            None,
            &mut backend,
        )
        .map_err(|e| format!("platform {tag}: {}: {}", e.code, e.message))?;
        (o, t)
    };
    match out {
        ExecOutcome::Success {
            value: Value::Str(h),
            ..
        } => String::from_utf8(h.bytes().to_vec()).map_err(|e| format!("utf8 {tag}: {e}")),
        other => Err(format!("av run {tag}: {other:?}")),
    }
}

fn retain_reachable_std_inputs(
    std_inputs: Vec<PackageModuleInput>,
    app_files: &[(String, String)],
) -> Vec<PackageModuleInput> {
    let mut by_id: BTreeMap<String, PackageModuleInput> = BTreeMap::new();
    for inp in std_inputs {
        by_id.insert(inp.id.clone(), inp);
    }
    let collect_std_refs = |src: &str, out: &mut Vec<String>| {
        for line in src.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("use std.") {
                if let Some(id) = rest.split('.').next() {
                    let clean = id.trim();
                    if !clean.is_empty() {
                        out.push(clean.to_string());
                    }
                }
            }
        }
    };
    let mut queue = Vec::new();
    for (_, src) in app_files {
        collect_std_refs(src, &mut queue);
    }
    let mut keep = std::collections::BTreeSet::new();
    while let Some(id) = queue.pop() {
        if !keep.insert(id.clone()) {
            continue;
        }
        if let Some(inp) = by_id.get(&id) {
            collect_std_refs(&inp.source, &mut queue);
        }
    }
    by_id
        .into_iter()
        .filter(|(id, _)| keep.contains(id))
        .map(|(_, inp)| inp)
        .collect()
}

fn run_av_auto_package_str_with_caps(
    tag: &str,
    files: &[(String, String)],
    max_slot_bytes: Option<usize>,
    platform_caps: &[&str],
) -> Result<String, String> {
    // The native lane runs the same closure as a built program; only the
    // executor-specific limits and platform grants stay on the AV.
    if platform_caps.is_empty() && max_slot_bytes.is_none() {
        return ace_aac_syntax_conformance::m4_native::run_native(tag, files);
    }
    let (raw_std_inputs, needs_in) =
        ace_source_query::modules::packages::assemble_auto_package_stdlib_inputs(files);
    // Keep only transitively imported std modules so debug test compile time
    // stays well below the 10.000s budget without changing any runtime oracle.
    let mut inputs = retain_reachable_std_inputs(raw_std_inputs, files);
    for (name, source) in files {
        inputs.push(PackageModuleInput {
            package: "app".to_string(),
            version: "0.1.0".to_string(),
            id: name.strip_suffix(".at").unwrap_or(name).to_string(),
            source: source.clone(),
            provider: None,
        });
    }
    let mut caps = vec![
        PACKAGES_CAPABILITY.to_string(),
        RUNTIME_TEXT_CAPABILITY.to_string(),
    ];
    if needs_in {
        caps.push(ace_core::source::packages::IN_CAPABILITY.to_string());
    }
    let product = ace_source_query::modules::packages::compile_package_product_auto(
        &inputs,
        "app::main",
        &caps,
        BUDGET,
    )
    .map_err(|ds| {
        format!(
            "{tag} compile: {} {} {} @{}..{}",
            ds[0].module,
            ds[0].diagnostic.code,
            ds[0].diagnostic.message,
            ds[0].diagnostic.span.start,
            ds[0].diagnostic.span.end
        )
    })?;
    exec_package_product_in_memory(tag, &product, max_slot_bytes, platform_caps)
}

fn run_av_auto_package_str(
    tag: &str,
    files: &[(String, String)],
    max_slot_bytes: Option<usize>,
) -> Result<String, String> {
    run_av_auto_package_str_with_caps(tag, files, max_slot_bytes, &[])
}

fn run_av_sys_str_with_caps(
    tag: &str,
    files: &[(String, String)],
    platform_caps: &[&str],
) -> Result<String, String> {
    if platform_caps.is_empty() {
        return ace_aac_syntax_conformance::m4_native::run_native(tag, files);
    }
    let mut ctx = ace_core::source::packages::PackageAssemblyContext::new(
        ace_core::source::packages::AssemblyBackend::Av,
        ace_core::source::packages::ProviderChoice::Auto,
        ace_core::source::packages::TargetOs::Linux,
    );
    let inputs = ace_source_query::modules::packages::assemble_stdlib_sys_inputs(
        files,
        "app::main",
        &mut ctx,
    )
    .map_err(|e| format!("{tag} assemble: {e}"))?;
    let product = ace_source_query::modules::packages::compile_assembled_aggregates_inputs(
        &inputs,
        "app::main",
        BUDGET,
        &ctx,
    )
    .map_err(|ds| {
        format!(
            "{tag} compile: {} {} {} @{}..{}",
            ds[0].module,
            ds[0].diagnostic.code,
            ds[0].diagnostic.message,
            ds[0].diagnostic.span.start,
            ds[0].diagnostic.span.end
        )
    })?;
    exec_package_product_in_memory(tag, &product, None, platform_caps)
}

fn run_av_str_with_caps(
    tag: &str,
    files: &[(String, String)],
    max_slot_bytes: Option<usize>,
    platform_caps: &[&str],
) -> Result<String, String> {
    let product = product_from_files(tag, files, "app::main")?;
    let dir = scratch(&format!("m4-1423-{tag}"));
    let av = ace_av::modules::packages::PackageAvTarget::cold(&dir, &product)
        .map_err(|e| format!("av cold {tag}: {e}"))?;
    let mut limits = ExecLimits {
        max_steps: 2_000_000_000,
        wall: std::time::Duration::from_secs(60),
        ..ExecLimits::default()
    };
    if let Some(slot_bytes) = max_slot_bytes {
        limits.max_slot_bytes = slot_bytes;
    }
    let (out, _trace) = if platform_caps.is_empty() {
        ace_av_core::execute_program(&av.current, &limits, &ace_av_core::CancelFlag::default())
    } else {
        let mut backend = ace_av_core::platform_io::CapturePlatformIo::default();
        let granted: Vec<String> = platform_caps.iter().map(|s| (*s).to_string()).collect();
        let (o, t, _) = ace_av_core::av::execute_program_platform(
            &av.current,
            &limits,
            &ace_av_core::CancelFlag::default(),
            &granted,
            None,
            &mut backend,
        )
        .map_err(|e| format!("platform {tag}: {}: {}", e.code, e.message))?;
        (o, t)
    };
    drop(av);
    std::fs::remove_dir_all(dir).map_err(|e| format!("av cleanup {tag}: {e}"))?;
    match out {
        ExecOutcome::Success {
            value: Value::Str(h),
            ..
        } => String::from_utf8(h.bytes().to_vec()).map_err(|e| format!("utf8 {tag}: {e}")),
        other => Err(format!("av run {tag}: {other:?}")),
    }
}

fn run_av_str(
    tag: &str,
    files: &[(String, String)],
    max_slot_bytes: Option<usize>,
) -> Result<String, String> {
    if max_slot_bytes.is_none() {
        return ace_aac_syntax_conformance::m4_native::run_native(tag, files);
    }
    run_av_str_with_caps(tag, files, max_slot_bytes, &[])
}

fn run_av_package_only(
    tag: &str,
    files: &[(String, String)],
) -> Result<ace_av_core::contract::ExecOutcome, String> {
    let inputs: Vec<PackageModuleInput> = files
        .iter()
        .map(|(name, source)| PackageModuleInput {
            package: "app".to_string(),
            version: "0.1.0".to_string(),
            id: name.strip_suffix(".at").unwrap_or(name).to_string(),
            source: source.clone(),
            provider: None,
        })
        .collect();
    let caps = vec![
        PACKAGES_CAPABILITY.to_string(),
        RUNTIME_TEXT_CAPABILITY.to_string(),
    ];
    let bound = bind_packages_auto(&inputs, "app::main", &caps, FrontBudget::WORK_OWNED_64MIB)
        .map_err(|d| {
            format!(
                "bind {tag}: {}: {}",
                d.diagnostic.code, d.diagnostic.message
            )
        })?;
    let resolved = resolve_with(&bound.program, &caps, SourceProfile::Auto)
        .map_err(|ds| format!("resolve {tag}: {}: {}", ds[0].code, ds[0].message))?;
    typecheck_with(&resolved, SourceProfile::Auto)
        .map_err(|ds| format!("typecheck {tag}: {}: {}", ds[0].code, ds[0].message))?;
    let parts = emit_resolved_packages_parts_profile(&resolved, &bound, tag, SourceProfile::Auto)
        .map_err(|ds| format!("emit {tag}: {}: {}", ds[0].code, ds[0].message))?;
    let checked =
        verify_auto_language(parts.bundle).map_err(|ds| format!("verify {tag}: {ds:?}"))?;
    let init_names: Vec<String> = bound
        .module_init_order
        .iter()
        .filter_map(|k| bound.module_init_fns.get(k).cloned())
        .collect();
    let mir =
        ace_lowering::lower_checked_ac_auto_package_with_init(&checked, "d_main", 1, &init_names)
            .map_err(|e| format!("lower {tag}: {e:?}"))?;
    let verified = ace_av_core::verify_mir(&mir).map_err(|e| format!("verify_mir {tag}: {e:?}"))?;
    let abc = ace_av_core::encode_abc(verified.module())
        .map_err(|e| format!("encode_abc {tag}: {e:?}"))?;
    let decoded =
        ace_av_core::decode_abc(&abc.to_flat()).map_err(|e| format!("decode_abc {tag}: {e:?}"))?;
    let loaded = ace_av_core::verify_abc(decoded, &verified.module().owner)
        .map_err(|e| format!("verify_abc {tag}: {e:?}"))?;
    let limits = ExecLimits {
        max_steps: 200_000_000,
        wall: std::time::Duration::from_secs(30),
        ..ExecLimits::default()
    };
    let (out, _) =
        ace_av_core::av::execute_entry(&loaded, &limits, &ace_av_core::CancelFlag::default(), &[]);
    Ok(out)
}

fn check_key_for(case_id: &str, check_id: &str, src: &str) -> CheckKey {
    CheckKey {
        case_id: case_id.to_string(),
        check_id: check_id.to_string(),
        source_file: format!("inline/{case_id}.at"),
        sibling_files: Vec::new(),
        syntax: "scalar".to_string(),
        source_sha256: sha256_hex(&sha256(src.as_bytes())),
        oracle_sha256: sha256_hex(&sha256(b"m4-1423-v02")),
    }
}

/// The Rust reference's execution-value lane (bind -> resolve -> typecheck ->
/// emit -> verify -> lower -> execute). `pub(crate)` for the PLAN-1432
/// consumer replay.
pub(crate) fn run_rust_scalar_exec_i32(src: &str) -> i32 {
    let inputs = vec![PackageModuleInput {
        package: "app".to_string(),
        version: "0.1.0".to_string(),
        id: "main".to_string(),
        source: src.to_string(),
        provider: None,
    }];
    let caps = vec![PACKAGES_CAPABILITY.to_string()];
    let bound = bind_packages_auto(&inputs, "app::main", &caps, BUDGET).expect("bind scalar");
    let resolved = resolve_with(&bound.program, &caps, SourceProfile::Auto).expect("resolve");
    typecheck_with(&resolved, SourceProfile::Auto).expect("typecheck");
    let parts =
        emit_resolved_packages_parts_profile(&resolved, &bound, "v02_exec", SourceProfile::Auto)
            .expect("emit hir");
    let checked = verify_auto_language(parts.bundle).expect("verify hir");
    let mir = ace_lowering::lower_checked_auto_language(&checked, "d_main", 1).expect("lower mir");
    let verified = ace_av_core::verify_mir(&mir).expect("verify mir");
    let abc = ace_av_core::encode_abc(verified.module()).expect("encode abc");
    let decoded = ace_av_core::decode_abc(&abc.to_flat()).expect("decode abc");
    let loaded = ace_av_core::verify_abc(decoded, &verified.module().owner).expect("verify abc");
    let (out, _) = ace_av_core::av::execute_entry(
        &loaded,
        &ExecLimits::default(),
        &ace_av_core::CancelFlag::default(),
        &[],
    );
    match out {
        ExecOutcome::Success {
            value: Value::I32(v),
            ..
        } => v,
        other => panic!("expected i32 14, got {other:?}"),
    }
}

fn rust_scalar_obs(src: &str, key: &CheckKey) -> FrontendObservation {
    let grammar = compile_profile(AUTO_SOURCE_GRAMMAR, "scalar").unwrap();
    let scanner = CompiledScanner::compile(&grammar).unwrap();
    let snap = Snapshot::from_text(&Rc::new(PageStore::new()), src);
    let parsed = parse_snapshot(&grammar, &scanner, &snap, &SyntaxBudget::default()).unwrap();
    let tree = parsed
        .tree
        .canonical()
        .replace("4294967295", "-1")
        .replace("n4294967293!", "n-2!");
    let diagnostics: Vec<DiagnosticEntry> = parsed
        .tree
        .diags
        .iter()
        .map(|d| DiagnosticEntry {
            start: d.start as usize,
            end: d.end as usize,
            message: d.message.clone(),
        })
        .collect();
    let stage = if diagnostics.is_empty() {
        ParseStage::ParseOk
    } else {
        ParseStage::ParseError
    };
    FrontendObservation {
        key: key.clone(),
        identity: ExecutionIdentity {
            frontend: FrontendExecutor::RustReference,
            entrypoint: "ace_syntax_runtime::parse::parse_snapshot".to_string(),
            build_version: env!("CARGO_PKG_VERSION").to_string(),
            platform: ExecutionIdentity::current_platform(),
            profile: "scalar".to_string(),
            grammar_sha256: sha256_hex(&sha256(AUTO_SOURCE_GRAMMAR.as_bytes())),
            status: ExecutionStatus::Executed,
        },
        stage,
        canonical_cst: tree,
        diagnostics,
        lossless: stage == ParseStage::ParseOk,
    }
}

const CONTRACT_DRIVER: &str = r#"use app.aace_frontend_rt.rt_int_to_str
use app.aace_frontend_rt.rt_str_to_paged_bytes
use app.aace_frontend_rt.paged_to_host_checked
use app.paged.paged_get
use app.paged.paged_len
use app.paged.paged_new
use app.semantic_tree.parse_semantic_source

fn main() Str {
    var pg = List<int>.new()
    var firsts = paged_new()
    var nullable = paged_new()
    var src256 = rt_str_to_paged_bytes("fn main() int { return 14 }")
    var src_host = paged_new()
    let _c = paged_to_host_checked(src256, src_host)
    var rows = paged_new()
    var diag = paged_new()
    let rc = parse_semantic_source(pg, 0, src_host, 0, 0, rows, diag, firsts, nullable)
    return "RC=" + rt_int_to_str(rc) + " ROWS=" + rt_int_to_str(paged_len(rows))
}
"#;

#[test]
fn v01_pinned_five_modules_compile_audit_32_and_reject_bad_combos() {
    run_on_big_stack(|| {
        let (_manifest, gen_files) = load_pinned_generated();

        // 1. Audit all 32 facade signatures against handwritten Auto files.
        let hw_refs: Vec<(&str, &str)> = vec![
            (
                "syntax_frontend.at",
                ace_aac_syntax_conformance::SYNTAX_FRONTEND,
            ),
            ("syntax_cst.at", ace_aac_syntax_conformance::CST_SOURCE),
            (
                "syntax_fstr.at",
                include_str!("../../../../aac/syntax/syntax_fstr.at"),
            ),
            (
                "syntax_program.at",
                ace_aac_syntax_conformance::PROGRAM_SOURCE,
            ),
            ("source_ast.at", ace_aac_syntax_conformance::SOURCE_AST),
            (
                "source_catalog.at",
                ace_aac_syntax_conformance::SOURCE_CATALOG,
            ),
        ];
        let hw_map = scan_pub_fns(&hw_refs);
        let gen_refs: Vec<(&str, &str)> = gen_files
            .iter()
            .map(|(n, s)| (n.as_str(), s.as_str()))
            .collect();
        let gen_map = scan_pub_fns(&gen_refs);

        let expected_diffs: BTreeMap<&str, (usize, usize)> = EXPECTED_ARITY_DIFFS
            .iter()
            .map(|(n, h, g)| (*n, (*h, *g)))
            .collect();

        for name in FACADE_32 {
            let (hw_file, hw_arity, hw_ret) = hw_map
                .get(name)
                .unwrap_or_else(|| panic!("missing handwritten facade fn {name}"));
            let (gen_file, gen_arity, gen_ret) = gen_map
                .get(name)
                .unwrap_or_else(|| panic!("missing generated facade fn {name}"));
            assert_eq!(
                hw_ret, gen_ret,
                "return type mismatch for {name}: {hw_file}->{hw_ret} vs {gen_file}->{gen_ret}"
            );
            if let Some(&(exp_hw, exp_gen)) = expected_diffs.get(name) {
                assert_eq!(
                    (*hw_arity, *gen_arity),
                    (exp_hw, exp_gen),
                    "arity drift for {name}"
                );
            } else {
                assert_eq!(
                    hw_arity, gen_arity,
                    "unexpected arity diff for {name}: {hw_file}={hw_arity} vs {gen_file}={gen_arity}"
                );
            }
        }
        assert_eq!(gen_map.get("parse_semantic_source").map(|x| x.1), Some(6));
        assert_eq!(
            gen_map.get("parse_semantic_source_host").map(|x| x.1),
            Some(6)
        );

        // 2. Real 5-module multi-module compile + run (no flattening, no handwritten syntax_*).
        let caller = r#"use app.aace_frontend_rt.flag_generated
use app.aace_frontend_rt.format_text_flag
use app.aace_frontend_rt.rt_int_to_str
use app.aace_gen_ast.aace_frontend_contract_version
use app.aace_gen_ast.aace_host_page_elems
use app.aace_gen_ast.aace_layout_page_elems
use app.aace_gen_ast.aace_max_source_bytes

fn main() Str {
    return "CV=" + rt_int_to_str(aace_frontend_contract_version()) + " MAX=" + rt_int_to_str(aace_max_source_bytes()) + " IP=" + rt_int_to_str(aace_layout_page_elems()) + " HP=" + rt_int_to_str(aace_host_page_elems()) + " GEN=" + rt_int_to_str(flag_generated()) + " FMT=" + rt_int_to_str(format_text_flag())
}
"#;
        let mut valid_files = gen_files.clone();
        valid_files.push(("main.at".to_string(), caller.to_string()));
        let out = run_av_package_only("v01-valid", &valid_files).expect("valid 5-module bundle");
        match out {
            ExecOutcome::Success {
                value: Value::Str(h),
                ..
            } => {
                assert_eq!(h.bytes(), b"CV=2 MAX=524288 IP=256 HP=32768 GEN=8 FMT=16");
            }
            other => panic!("unexpected outcome: {other:?}"),
        }

        // 3. Negative: remove each generated module in a copy -> must fail closed.
        for drop_name in GENERATED_FILES {
            let mut stripped = gen_files.clone();
            stripped.retain(|(n, _)| n != drop_name);
            stripped.push(("main.at".to_string(), caller.to_string()));
            let err = run_av_package_only(&format!("v01-drop-{drop_name}"), &stripped)
                .err()
                .unwrap_or_else(|| panic!("removing {drop_name} must fail"));
            assert!(
                err.contains("bind") || err.contains("source.module"),
                "expected module-bind failure when dropping {drop_name}, got: {err}"
            );
        }

        // 4. Negative: remove a required caller import -> must fail closed.
        let caller_missing_import =
            caller.replace("use app.aace_frontend_rt.format_text_flag\n", "");
        let mut missing_imp = gen_files.clone();
        missing_imp.push(("main.at".to_string(), caller_missing_import));
        let err_imp = run_av_package_only("v01-missing-import", &missing_imp)
            .err()
            .expect("missing caller import must fail");
        assert!(
            err_imp.contains("resolve") || err_imp.contains("bind"),
            "unexpected error for missing import: {err_imp}"
        );

        // 5. Negative: alter parameter arity on `project_format_text` and `parse_semantic_source`.
        let mut bad_arity = gen_files.clone();
        for (n, s) in &mut bad_arity {
            if n == "aace_gen_ast.at" {
                let before = "pub fn project_format_text(nodes List<List<int>>, decls List<List<int>>, captures List<List<int>>) int {";
                assert!(s.contains(before));
                *s = s.replace(
                    before,
                    "pub fn project_format_text(nodes List<List<int>>, decls List<List<int>>) int {",
                );
            }
        }
        bad_arity.push(("main.at".to_string(), caller.to_string()));
        let err = run_av_package_only("v01-bad-arity", &bad_arity)
            .err()
            .expect("altered project_format_text arity must fail");
        assert!(
            err.contains("resolve")
                || err.contains("typecheck")
                || err.contains("bind")
                || err.contains("emit"),
            "unexpected error for bad arity: {err}"
        );

        let mut bad_sem_arity = gen_files.clone();
        for (n, s) in &mut bad_sem_arity {
            if n == "aace_gen_ast.at" {
                let before = "pub fn parse_semantic_source(src List<List<int>>, id int, origin int, rows List<List<int>>, diagnostic List<List<int>>, captures List<List<int>>) int {";
                assert!(s.contains(before));
                *s = s.replace(
                    before,
                    "pub fn parse_semantic_source(src List<List<int>>, id int, origin int, rows List<List<int>>, diagnostic List<List<int>>) int {",
                );
            }
        }
        bad_sem_arity.push(("main.at".to_string(), caller.to_string()));
        let err_sem = run_av_package_only("v01-bad-sem-arity", &bad_sem_arity)
            .err()
            .expect("altered parse_semantic_source arity must fail");
        assert!(
            err_sem.contains("resolve")
                || err_sem.contains("typecheck")
                || err_sem.contains("bind")
                || err_sem.contains("emit"),
            "unexpected error for bad parse_semantic_source arity: {err_sem}"
        );

        // 5b. Also alter a parameter signature in a copy where the body stays valid,
        //     forcing a true cross-module `typecheck` rejection on the caller.
        let mut bad_sig_only = gen_files.clone();
        for (n, s) in &mut bad_sig_only {
            if n == "aace_frontend_rt.at" {
                let before = "pub fn format_text_flag() int { return 16 }";
                assert!(s.contains(before));
                *s = s.replace(
                    before,
                    "pub fn format_text_flag(extra int) int { return 16 + extra }",
                );
            }
        }
        bad_sig_only.push(("main.at".to_string(), caller.to_string()));
        let err_sig = run_av_package_only("v01-bad-sig-only", &bad_sig_only)
            .err()
            .expect("extra required param on format_text_flag must fail");
        assert!(
            err_sig.contains("typecheck")
                || err_sig.contains("resolve")
                || err_sig.contains("bind"),
            "unexpected error for extra param: {err_sig}"
        );

        // 6. Documented profile boundary (r02 finding): generated `SourceProfile::Auto` modules
        //    must be explicitly refused by the restricted `SourceProfile::Aggregates` lane.
        let agg_mods = generated_semantic_modules(&gen_files, caller);
        let agg_err = product_from_files("v01-agg-refusal", &agg_mods, "app::main")
            .err()
            .expect("generated Auto modules must not silently pass Aggregates lane");
        assert!(
            agg_err.contains("source.syntax"),
            "expected explicit source.syntax refusal on Aggregates lane, got: {agg_err}"
        );
    });
}

#[test]
fn v02_semantic_tree_generated_ast_and_bad_source() {
    run_on_big_stack(|| {
        let (_manifest, gen_files) = load_pinned_generated();

        let gen_driver = r#"use app.aace_frontend_rt.rt_int_to_str
use app.aace_frontend_rt.rt_str_to_paged_bytes
use app.aace_frontend_rt.paged_to_host_checked
use app.paged.paged_get
use app.paged.paged_len
use app.paged.paged_new
use app.semantic_tree.active_frontend_contract
use app.semantic_tree.active_frontend_id
use app.semantic_tree.end_of
use app.semantic_tree.flags_of
use app.semantic_tree.kind
use app.semantic_tree.origin_of
use app.semantic_tree.parse_semantic_source
use app.semantic_tree.parent
use app.semantic_tree.role
use app.semantic_tree.row_count
use app.semantic_tree.source_id
use app.semantic_tree.start_of

fn dump_case(label Str, src Str) Str {
    var pg = List<int>.new()
    var firsts = paged_new()
    var nullable = paged_new()
    var src256 = rt_str_to_paged_bytes(src)
    var src_host = paged_new()
    let _c = paged_to_host_checked(src256, src_host)
    var rows = paged_new()
    var diag = paged_new()
    let rc = parse_semantic_source(pg, 0, src_host, 0, 0, rows, diag, firsts, nullable)
    var out = label + " ID=" + active_frontend_id() + " CV=" + rt_int_to_str(active_frontend_contract()) + " RC=" + rt_int_to_str(rc) + " DIAG=" + rt_int_to_str(paged_len(diag)) + " ROWS=" + rt_int_to_str(row_count(rows)) + "\n"
    if (rc >= 0) {
        var r = 0
        let n = row_count(rows)
        for (r < n) {
            out = out + "ROW " + rt_int_to_str(parent(rows, r)) + " " + role(pg, rows, r) + " " + kind(pg, rows, r) + " " + rt_int_to_str(flags_of(rows, r)) + " " + rt_int_to_str(start_of(rows, r)) + " " + rt_int_to_str(end_of(rows, r)) + " " + rt_int_to_str(source_id(rows, r)) + " " + rt_int_to_str(origin_of(rows, r)) + "\n"
            r = r + 1
        }
    } else {
        if (paged_len(diag) >= 4) {
            var di = 0
            let dn = paged_len(diag) / 4
            for (di < dn) {
                out = out + "DIAG " + rt_int_to_str(diag.get(0).get(di * 4)) + " " + rt_int_to_str(diag.get(0).get(di * 4 + 1)) + " " + rt_int_to_str(diag.get(0).get(di * 4 + 2)) + " " + rt_int_to_str(diag.get(0).get(di * 4 + 3)) + "\n"
                di = di + 1
            }
        }
    }
    return out
}

fn main() Str {
    return dump_case("OK", "fn main() int { return 2 + 3 * 4 }") + dump_case("BAD", "fn main() int { return 2 + 3 * 4")
}
"#;
        let gen_mods = generated_semantic_modules(&gen_files, gen_driver);
        let gen_out = run_av_auto_package_str("v02-gen", &gen_mods, None)
            .expect("generated semantic_tree run");
        assert!(
            gen_out.contains("OK ID=generated-auto-av CV=2 "),
            "{gen_out}"
        );
        assert!(
            gen_out.contains("BAD ID=generated-auto-av CV=2 RC=-7 "),
            "{gen_out}"
        );
        assert!(
            gen_out.contains("ROWS=0\nDIAG "),
            "bad source must publish 0 rows and raw diag:\n{gen_out}"
        );
        let norm_gen = gen_out.replace("ID=generated-auto-av", "ID=<LANE>");
        assert_eq!(norm_gen, EXPECTED_V02_SEMANTIC_TREE_DUMP, "{gen_out}");
    });
}

#[test]
fn v02_semantic_tree_handwritten_ast_and_bad_source() {
    run_on_big_stack(|| {
        let hw_driver = r#"use app.paged.paged_from_flat
use app.paged.paged_get
use app.paged.paged_len
use app.paged.paged_new
use app.semantic_tree.active_frontend_contract
use app.semantic_tree.active_frontend_id
use app.semantic_tree.end_of
use app.semantic_tree.flags_of
use app.semantic_tree.kind
use app.semantic_tree.origin_of
use app.semantic_tree.parse_semantic_source
use app.semantic_tree.parent
use app.semantic_tree.role
use app.semantic_tree.row_count
use app.semantic_tree.source_id
use app.semantic_tree.start_of
use app.syntax_frontend.fetch_parts
use app.syntax_frontend.str_to_bytes
use app.syntax_parse.first_sets_into
use app.syntax_program.decode_program_parts
use std.conv.from_int

fn dump_case(label Str, src Str) Str {
    var pg = decode_program_parts(fetch_parts("scalar"))
    var firsts = paged_new()
    var nullable = paged_new()
    first_sets_into(pg, firsts, nullable)
    var src_host = paged_from_flat(str_to_bytes(src))
    var rows = paged_new()
    var diag = paged_new()
    let rc = parse_semantic_source(pg, 0, src_host, 0, 0, rows, diag, firsts, nullable)
    var out = label + " ID=" + active_frontend_id() + " CV=" + from_int(active_frontend_contract()) + " RC=" + from_int(rc) + " DIAG=" + from_int(paged_len(diag)) + " ROWS=" + from_int(row_count(rows)) + "\n"
    if (rc >= 0) {
        var r = 0
        let n = row_count(rows)
        for (r < n) {
            out = out + "ROW " + from_int(parent(rows, r)) + " " + role(pg, rows, r) + " " + kind(pg, rows, r) + " " + from_int(flags_of(rows, r)) + " " + from_int(start_of(rows, r)) + " " + from_int(end_of(rows, r)) + " " + from_int(source_id(rows, r)) + " " + from_int(origin_of(rows, r)) + "\n"
            r = r + 1
        }
    } else {
        if (paged_len(diag) >= 4) {
            var di = 0
            let dn = paged_len(diag) / 4
            for (di < dn) {
                out = out + "DIAG " + from_int(paged_get(diag, di * 4)) + " " + from_int(paged_get(diag, di * 4 + 1)) + " " + from_int(paged_get(diag, di * 4 + 2)) + " " + from_int(paged_get(diag, di * 4 + 3)) + "\n"
                di = di + 1
            }
        }
    }
    return out
}

fn main() Str {
    return dump_case("OK", "fn main() int { return 2 + 3 * 4 }") + dump_case("BAD", "fn main() int { return 2 + 3 * 4")
}
"#;
        let hw_mods = handwritten_semantic_modules(hw_driver);
        let hw_out = run_av_str("v02-hw", &hw_mods, None).expect("handwritten semantic_tree run");
        assert!(
            hw_out.contains("OK ID=handwritten-auto-av CV=2 "),
            "{hw_out}"
        );
        assert!(
            hw_out.contains("BAD ID=handwritten-auto-av CV=2 RC=-7 "),
            "{hw_out}"
        );
        assert!(
            hw_out.contains("ROWS=0\nDIAG "),
            "bad source must publish 0 rows and raw diag:\n{hw_out}"
        );
        let norm_hw = hw_out.replace("ID=handwritten-auto-av", "ID=<LANE>");
        assert_eq!(norm_hw, EXPECTED_V02_SEMANTIC_TREE_DUMP, "{hw_out}");
    });
}

const BINDING_PLATFORM_CAPS: &[&str] = &[
    "platform.clock",
    "platform.mem",
    "platform.io.write",
    "platform.io.stdout",
    "platform.io.stderr",
    "platform.io.stdin",
    "platform.file",
    "platform.file.path",
    "platform.env",
    "platform.entropy",
    "platform.process",
    "platform.process.argv",
];

#[test]
fn v02_generated_shared_binding() {
    run_on_big_stack(|| {
        let (_manifest, gen_files) = load_pinned_generated();

        let gen_bind_driver = r#"use app.aace_frontend_rt.rt_int_to_str
use app.aace_frontend_rt.rt_str_to_paged_bytes
use app.aace_frontend_rt.paged_to_host_checked
use app.binding.bind_source
use app.paged.paged_get
use app.paged.paged_len
use app.paged.paged_new
use app.paged.paged_push
use app.semantic_tree.active_frontend_id
use app.semantic_tree.add_module_name
use app.semantic_tree.append_source
use app.semantic_tree.build_child_index
use app.semantic_tree.parse_semantic_source

fn digest_paged(p List<List<int>>) int {
    var h = 7
    let n = paged_len(p)
    var i = 0
    for (i < n) {
        let v = (paged_get(p, i) + 1009) % 10000007
        h = (h * 131 + v) % 10000007
        if (h < 0) { h = h + 10000007 }
        i = i + 1
    }
    return h
}

fn main() Str {
    var pg = List<int>.new()
    var firsts = paged_new()
    var nullable = paged_new()
    var src256 = rt_str_to_paged_bytes("fn main() int { return 2 + 3 * 4 }")
    var src_host = paged_new()
    let _c = paged_to_host_checked(src256, src_host)
    var rows = paged_new()
    var diag = paged_new()
    let rc = parse_semantic_source(pg, 0, src_host, 0, 0, rows, diag, firsts, nullable)
    var proj_src = paged_new()
    var proj_ast = paged_new()
    var bases = paged_new()
    var roots = paged_new()
    var modules = paged_new()
    add_module_name(modules, "main")
    let app_ok = append_source(src_host, rows, proj_src, proj_ast, bases, roots)
    var links = paged_new()
    let link_ok = build_child_index(proj_ast, links)
    var decls = paged_new()
    var uses = paged_new()
    var mappings = paged_new()
    var note = List<Str>.new()
    var errors = List<int>.new()
    var fuel = List<int>.new()
    fuel.push(100000)
    var foreign_names = paged_new()
    let b = bind_source(pg, proj_ast, links, proj_src, modules, roots, false, foreign_names, decls, uses, mappings, note, errors, fuel, 999999999999i64)
    var ok_flag = 0
    if (app_ok && link_ok) { ok_flag = 1 }
    return "ID=" + active_frontend_id() + " P=" + rt_int_to_str(rc) + " OK=" + rt_int_to_str(ok_flag) + " B=" + rt_int_to_str(b) + " D=" + rt_int_to_str(paged_len(decls)) + ":" + rt_int_to_str(digest_paged(decls)) + " U=" + rt_int_to_str(paged_len(uses)) + ":" + rt_int_to_str(digest_paged(uses)) + " M=" + rt_int_to_str(paged_len(mappings)) + ":" + rt_int_to_str(digest_paged(mappings)) + " E=" + rt_int_to_str(errors.len())
}
"#;
        let mut gen_bind_mods = generated_semantic_modules(&gen_files, gen_bind_driver);
        gen_bind_mods.push((
            "platform_data.at".to_string(),
            ace_aac_syntax_conformance::platform_signatures_source(),
        ));
        gen_bind_mods.push(("binding.at".to_string(), BINDING_AT.to_string()));
        let gen_bind_out = run_av_auto_package_str_with_caps(
            "v02-gen-bind",
            &gen_bind_mods,
            None,
            BINDING_PLATFORM_CAPS,
        )
        .expect("generated shared binding run");
        assert!(
            gen_bind_out.starts_with("ID=generated-auto-av "),
            "{gen_bind_out}"
        );
        assert_eq!(
            gen_bind_out.replace("ID=generated-auto-av", "ID=<LANE>"),
            "ID=<LANE> P=30 OK=1 B=0 D=90:2097589 U=30:3091598 M=0:7 E=0",
            "{gen_bind_out}"
        );
    });
}

#[test]
fn v02_exec_14_and_bad_source_blocks_hir() {
    run_on_big_stack(|| {
        // Execute valid source through checked HIR/MIR/ABC/AV -> 14.
        assert_eq!(run_rust_scalar_exec_i32(V02_VALID_SRC), 14);

        // Broken source must fail before publishing Checked HIR.
        let bad_inputs = vec![PackageModuleInput {
            package: "app".to_string(),
            version: "0.1.0".to_string(),
            id: "main".to_string(),
            source: V02_BROKEN_SRC.to_string(),
            provider: None,
        }];
        let bad_err = bind_packages_auto(
            &bad_inputs,
            "app::main",
            &[PACKAGES_CAPABILITY.to_string()],
            BUDGET,
        )
        .err()
        .expect("broken source must not bind/publish Checked HIR");
        assert!(
            bad_err.diagnostic.code.starts_with("source."),
            "unexpected bad-source diagnostic: {:?}",
            bad_err.diagnostic
        );
    });
}

#[test]
fn v02_handwritten_shared_binding_parity() {
    run_on_big_stack(|| {
        let hw_bind_driver = r#"use app.binding.bind_source
use app.paged.paged_from_flat
use app.paged.paged_get
use app.paged.paged_len
use app.paged.paged_new
use app.semantic_tree.active_frontend_id
use app.semantic_tree.add_module_name
use app.semantic_tree.append_source
use app.semantic_tree.build_child_index
use app.semantic_tree.parse_semantic_source
use app.syntax_frontend.fetch_parts
use app.syntax_frontend.str_to_bytes
use app.syntax_parse.first_sets_into
use app.syntax_program.decode_program_parts
use std.conv.from_int

fn digest_paged(p List<List<int>>) int {
    var h = 7
    let n = paged_len(p)
    var i = 0
    for (i < n) {
        let v = (paged_get(p, i) + 1009) % 10000007
        h = (h * 131 + v) % 10000007
        if (h < 0) { h = h + 10000007 }
        i = i + 1
    }
    return h
}

fn main() Str {
    var pg = decode_program_parts(fetch_parts("scalar"))
    var firsts = paged_new()
    var nullable = paged_new()
    first_sets_into(pg, firsts, nullable)
    var src_host = paged_from_flat(str_to_bytes("fn main() int { return 2 + 3 * 4 }"))
    var rows = paged_new()
    var diag = paged_new()
    let rc = parse_semantic_source(pg, 0, src_host, 0, 0, rows, diag, firsts, nullable)
    var proj_src = paged_new()
    var proj_ast = paged_new()
    var bases = paged_new()
    var roots = paged_new()
    var modules = paged_new()
    add_module_name(modules, "main")
    let app_ok = append_source(src_host, rows, proj_src, proj_ast, bases, roots)
    var links = paged_new()
    let link_ok = build_child_index(proj_ast, links)
    var decls = paged_new()
    var uses = paged_new()
    var mappings = paged_new()
    var note = List<Str>.new()
    var errors = List<int>.new()
    var fuel = List<int>.new()
    fuel.push(100000)
    var foreign_names = paged_new()
    let b = bind_source(pg, proj_ast, links, proj_src, modules, roots, false, foreign_names, decls, uses, mappings, note, errors, fuel, 999999999999i64)
    var ok_flag = 0
    if (app_ok && link_ok) { ok_flag = 1 }
    return "ID=" + active_frontend_id() + " P=" + from_int(rc) + " OK=" + from_int(ok_flag) + " B=" + from_int(b) + " D=" + from_int(paged_len(decls)) + ":" + from_int(digest_paged(decls)) + " U=" + from_int(paged_len(uses)) + ":" + from_int(digest_paged(uses)) + " M=" + from_int(paged_len(mappings)) + ":" + from_int(digest_paged(mappings)) + " E=" + from_int(errors.len())
}
"#;
        let mut hw_bind_mods = handwritten_semantic_modules(hw_bind_driver);
        // Drop syntax modules unreachable from `semantic_frontend` + `binding`
        // to keep the debug AV compile fast without changing any oracle.
        hw_bind_mods.retain(|(name, _)| {
            !matches!(
                name.as_str(),
                "syntax_smoke.at"
                    | "syntax_incremental.at"
                    | "syntax_snapshot.at"
                    | "syntax_format_edit.at"
                    | "source_position.at"
                    | "digest.at"
            )
        });
        hw_bind_mods.push((
            "platform_data.at".to_string(),
            ace_aac_syntax_conformance::platform_signatures_source(),
        ));
        hw_bind_mods.push(("binding.at".to_string(), BINDING_AT.to_string()));
        let hw_bind_out =
            run_av_sys_str_with_caps("v02-hw-bind", &hw_bind_mods, BINDING_PLATFORM_CAPS)
                .expect("handwritten shared binding run");
        assert!(
            hw_bind_out.starts_with("ID=handwritten-auto-av "),
            "{hw_bind_out}"
        );
        assert_eq!(
            hw_bind_out.replace("ID=handwritten-auto-av", "ID=<LANE>"),
            "ID=<LANE> P=30 OK=1 B=0 D=90:2097589 U=30:3091598 M=0:7 E=0",
            "{hw_bind_out}"
        );
    });
}

#[test]
fn v02_compare_frontends_rust_hw_and_generated_cst() {
    run_on_big_stack(|| {
        let (_manifest, gen_files) = load_pinned_generated();
        let key_ok = check_key_for("v02-ok", "cst", V02_VALID_SRC);
        let rust_ok = rust_scalar_obs(V02_VALID_SRC, &key_ok);
        // Exercise the REAL generated adapter strict + tolerant entries and
        // derive stage/diagnostics/losslessness from the observed report
        // instead of hard-coding ParseOk / lossless:true after dropping DIAGS.
        let gen_driver = format!(
            r#"use app.aace_frontend_rt.rt_int_to_str
use app.aace_frontend_rt.rt_str_to_paged_bytes
use app.aace_frontend_rt.paged_to_host_checked
use app.paged.paged_len
use app.paged.paged_new
use app.semantic_frontend.frontend_parse_semantic_source
use app.semantic_frontend.frontend_observe_semantic_source
use app.semantic_frontend.frontend_cst_canonical
use app.semantic_frontend.frontend_ast_stride
use app.semantic_frontend.frontend_render_diagnostics

fn main() Str {{
    var pg = List<int>.new()
    var firsts = paged_new()
    var nullable = paged_new()
    var src256 = rt_str_to_paged_bytes({V02_VALID_SRC:?})
    var host = paged_new()
    let _n = paged_to_host_checked(src256, host)
    var rows = paged_new()
    var diag = paged_new()
    let strict_rc = frontend_parse_semantic_source(pg, 0, host, 0, 0, rows, diag, firsts, nullable)
    var meta = List<int>.new()
    meta.push(0)
    var trees = paged_new()
    var edges = paged_new()
    var decls = paged_new()
    var orows = paged_new()
    var odiag = paged_new()
    var caps = paged_new()
    let obs_rc = frontend_observe_semantic_source(pg, 0, host, 0, 0, meta, trees, edges, decls, orows, odiag, caps)
    var out = "STRICT=" + rt_int_to_str(strict_rc) + " STROWS=" + rt_int_to_str(paged_len(rows) / frontend_ast_stride()) + " OBS=" + rt_int_to_str(obs_rc) + " OROWS=" + rt_int_to_str(paged_len(orows) / frontend_ast_stride()) + " OD=" + rt_int_to_str(paged_len(odiag) / 4) + "\n"
    out = out + "CST\n" + frontend_cst_canonical(trees, edges, decls, meta.get(0))
    out = out + "DIAGS\n" + frontend_render_diagnostics(odiag)
    return out
}}
"#
        );
        let gen_cst_driver_mods = generated_semantic_modules(&gen_files, &gen_driver);
        let gen_cst_raw = run_av_auto_package_str("v02-gen-cst", &gen_cst_driver_mods, None)
            .expect("generated cst compare run");
        let (head, rest) = gen_cst_raw.split_once("\n").unwrap();
        assert!(
            head.contains("STRICT=30 STROWS=30 OBS=30 OROWS=30 OD=0"),
            "{gen_cst_raw}"
        );
        let (cst_part, diag_part) = rest.split_once("DIAGS\n").unwrap();
        let cst_body = cst_part.strip_prefix("CST\n").unwrap().to_string();
        let gen_diags: Vec<DiagnosticEntry> = diag_part
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|line| {
                let (span, message) = line.split_once(' ').expect("diag span/message");
                let (s, e) = span.split_once("..").expect("diag range");
                DiagnosticEntry {
                    start: s.parse().unwrap(),
                    end: e.parse().unwrap(),
                    message: message.to_string(),
                }
            })
            .collect();
        let gen_stage = if gen_diags.is_empty() {
            ParseStage::ParseOk
        } else {
            ParseStage::ParseError
        };
        let gen_ok = FrontendObservation {
            key: key_ok.clone(),
            identity: ExecutionIdentity {
                frontend: FrontendExecutor::GeneratedAutoAv,
                entrypoint: "app.semantic_frontend.frontend_observe_semantic_source".to_string(),
                build_version: env!("CARGO_PKG_VERSION").to_string(),
                platform: ExecutionIdentity::current_platform(),
                profile: "scalar".to_string(),
                grammar_sha256: sha256_hex(&sha256(AUTO_SOURCE_GRAMMAR.as_bytes())),
                status: ExecutionStatus::Executed,
            },
            stage: gen_stage,
            canonical_cst: cst_body,
            diagnostics: gen_diags,
            lossless: head.contains("STRICT=30 STROWS=30"),
        };
        let hw_ok = super::corpus::run_handwritten_auto_av("v02-hw-cst", V02_VALID_SRC, &key_ok);
        let report = compare_frontends(
            FrontendExecutor::RustReference,
            FrontendExecutor::HandwrittenAutoAv,
            &[rust_ok],
            &[hw_ok],
            Some(&[gen_ok]),
            true,
        );
        assert!(
            report.is_full_m4_pass(),
            "compare_frontends failed: {report:?}"
        );
    });
}

#[test]
fn v03_cross_page_boundaries_and_bad_layout_utf8() {
    run_on_big_stack(|| {
        let (_manifest, gen_files) = load_pinned_generated();

        let boundary_driver = r#"use app.aace_frontend_rt.paged_check_layout
use app.aace_frontend_rt.paged_from_host_checked
use app.aace_frontend_rt.paged_get
use app.aace_frontend_rt.paged_len
use app.aace_frontend_rt.paged_new
use app.aace_frontend_rt.paged_push
use app.aace_frontend_rt.paged_to_host_checked
use app.aace_frontend_rt.rt_int_to_str
use app.semantic_tree.parse_semantic_source

fn check_len(n int) Str {
    var internal = paged_new()
    var i = 0
    for (i < n) {
        paged_push(internal, i % 97)
        i = i + 1
    }
    var host = paged_new()
    let to_n = paged_to_host_checked(internal, host)
    var back = paged_new()
    let from_n = paged_from_host_checked(host, back)
    var ok = 1
    if (to_n != n || from_n != n || paged_len(back) != n) { ok = 0 }
    if (paged_check_layout(host, 32768) != 0 || paged_check_layout(back, 256) != 0) { ok = 0 }
    if (ok == 1) {
        if (paged_get(back, 0) != 0 || paged_get(back, n - 1) != (n - 1) % 97) { ok = 0 }
    }
    return "N=" + rt_int_to_str(n) + ":" + rt_int_to_str(ok) + " "
}

fn check_bad_layout() Str {
    var pg = List<int>.new()
    var firsts = paged_new()
    var nullable = paged_new()
    var bad_host = paged_new()
    var short_page = List<int>.new()
    short_page.push(102)
    bad_host.push(short_page.move)
    var p2 = List<int>.new()
    p2.push(110)
    bad_host.push(p2.move)
    var rows = paged_new()
    var diag = paged_new()
    let rc = parse_semantic_source(pg, 0, bad_host, 0, 0, rows, diag, firsts, nullable)
    return "BAD_LAYOUT=" + rt_int_to_str(rc) + " ROWS=" + rt_int_to_str(paged_len(rows))
}

fn check_bad_utf8() Str {
    var pg = List<int>.new()
    var firsts = paged_new()
    var nullable = paged_new()
    var bad = paged_new()
    var page = List<int>.new()
    page.push(255)
    bad.push(page.move)
    var rows = paged_new()
    var diag = paged_new()
    let rc = parse_semantic_source(pg, 0, bad, 0, 0, rows, diag, firsts, nullable)
    return " BAD_UTF8=" + rt_int_to_str(rc) + " UROWS=" + rt_int_to_str(paged_len(rows))
}

fn check_bad_mode_and_nonempty_out() Str {
    var pg = List<int>.new()
    var firsts = paged_new()
    var nullable = paged_new()
    var src = paged_new()
    var p = List<int>.new()
    p.push(102)
    src.push(p.move)
    var rows = paged_new()
    var diag = paged_new()
    let bad_mode = parse_semantic_source(pg, 1, src, 0, 0, rows, diag, firsts, nullable)
    var nonempty_rows = paged_new()
    paged_push(nonempty_rows, 7)
    let bad_out = parse_semantic_source(pg, 0, src, 0, 0, nonempty_rows, diag, firsts, nullable)
    return " BAD_MODE=" + rt_int_to_str(bad_mode) + " BAD_OUT=" + rt_int_to_str(bad_out)
}

fn main() Str {
    return check_len(255) + check_len(256) + check_len(257) + check_len(513) + check_bad_layout() + check_bad_utf8() + check_bad_mode_and_nonempty_out()
}
"#;
        let mods = generated_semantic_modules(&gen_files, boundary_driver);
        let out = run_av_auto_package_str("v03-boundary", &mods, None).expect("v03 boundary run");
        assert_eq!(
            out, "N=255:1 N=256:1 N=257:1 N=513:1 BAD_LAYOUT=-9 ROWS=0 BAD_UTF8=-4 UROWS=0 BAD_MODE=-10 BAD_OUT=-9",
            "unexpected boundary output: {out}"
        );
    });
}

#[test]
fn v03_real_cross_page_source_parse_generated_and_handwritten() {
    // PLAN-1428 T-02b: full parse of a real source whose bytes cross the
    // internal 256-element page boundary (and several 256-element pages),
    // proving the generated adapter accepts real multi-page input (not only
    // tiny samples) and that strict admission still reports the real trailing
    // declaration count. Host 32,768 B boundary parse runs natively in
    // `m4::generated_project::v03_generated_project_native_prepared_driver`.
    run_on_big_stack(|| {
        let (_manifest, gen_files) = load_pinned_generated();
        // 300+ byte comment prefix padded so `fn main` starts across the
        // 256-byte internal page boundary (multi-page source); the host
        // 32,768 B cross-page parse runs natively in `m4::generated_project::v03`
        // (AV debug cannot afford 32 KiB of paged access; see PLAN-1424 report).
        let pad1 = "a".repeat(300);
        let pad2 = "b".repeat(1800);
        let src = format!(
            "// {pad1}\nfn first() int {{ return 1 }}\n// {pad2}\nfn main() int {{ return 2 }}\n"
        );
        assert!(
            src.len() > 256,
            "sample must cross internal page: {}",
            src.len()
        );
        let main_start = src.find("fn main").unwrap();
        let driver = format!(
            r#"use app.aace_frontend_rt.rt_int_to_str
use app.aace_frontend_rt.rt_str_to_paged_bytes
use app.aace_frontend_rt.paged_to_host_checked
use app.aace_frontend_rt.paged_len
use app.aace_frontend_rt.paged_new
use app.semantic_frontend.frontend_parse_semantic_source
use app.semantic_frontend.frontend_observe_semantic_source
use app.semantic_frontend.frontend_ast_stride

fn main() Str {{
    let src = {src:?}
    var trip = rt_str_to_paged_bytes(src)
    var host = paged_new()
    let _n = paged_to_host_checked(trip, host)
    var rows = paged_new()
    var diag = paged_new()
    let strict = frontend_parse_semantic_source(List<int>.new(), 0, host, 0, 0, rows, diag, paged_new(), paged_new())
    var meta = List<int>.new()
    meta.push(0)
    var trees = paged_new()
    var edges = paged_new()
    var decls = paged_new()
    var orows = paged_new()
    var odiag = paged_new()
    var caps = paged_new()
    let obs = frontend_observe_semantic_source(List<int>.new(), 0, host, 0, 0, meta, trees, edges, decls, orows, odiag, caps)
    return "LEN=" + rt_int_to_str(paged_len(host)) + " STRICT=" + rt_int_to_str(strict) + " OBS=" + rt_int_to_str(obs) + " DIAGS=" + rt_int_to_str(paged_len(odiag) / 4)
}}
"#
        );
        let mods = generated_semantic_modules(&gen_files, &driver);
        let out =
            run_av_auto_package_str("v03-real-page", &mods, None).expect("real cross-page parse");
        assert_eq!(
            out,
            format!("LEN={} STRICT=39 OBS=39 DIAGS=0", src.len()),
            "unexpected cross-page output (main starts at {main_start})"
        );
    });
}

#[test]
fn v03_contract_version_mismatch_refused_without_fallback() {
    run_on_big_stack(|| {
        let (_manifest, mut bad_contract_files) = load_pinned_generated();
        for (n, s) in &mut bad_contract_files {
            if n == "aace_gen_ast.at" {
                let target = "pub fn aace_frontend_contract_version() int { return 2 }";
                assert!(s.contains(target));
                *s = s.replace(
                    target,
                    "pub fn aace_frontend_contract_version() int { return 99 }",
                );
            }
        }
        let bad_contract_mods = generated_semantic_modules(&bad_contract_files, CONTRACT_DRIVER);
        let contract_out = run_av_auto_package_str("v03-bad-contract", &bad_contract_mods, None)
            .expect("contract refusal");
        assert_eq!(contract_out, "RC=-10 ROWS=0");
    });
}

#[test]
fn v03_flag_constant_mismatch_refused_without_fallback() {
    run_on_big_stack(|| {
        let (_manifest, mut bad_flag_files) = load_pinned_generated();
        for (n, s) in &mut bad_flag_files {
            if n == "aace_frontend_rt.at" {
                let target = "pub fn format_text_flag() int { return 16 }";
                assert!(s.contains(target));
                *s = s.replace(target, "pub fn format_text_flag() int { return 8 }");
            }
        }
        let bad_flag_mods = generated_semantic_modules(&bad_flag_files, CONTRACT_DRIVER);
        let flag_out =
            run_av_auto_package_str("v03-bad-flag", &bad_flag_mods, None).expect("flag refusal");
        assert_eq!(flag_out, "RC=-10 ROWS=0");
    });
}
