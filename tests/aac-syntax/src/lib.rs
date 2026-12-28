//! PLAN-1046 AAC syntax/source conformance lane.
//!
//! The Auto syntax runtime lives in `experimental/ace/aac/syntax/*.at` (and
//! the source projection / module catalog in `aac/source/*.at`): it is the
//! AAC stage driver implementing the unified grammar's tokenization, parse,
//! CST, incremental edit, positions, AST projection and module/#in catalog
//! **in Auto**, compiled by Gen0 on the assembled packages-aggregates-ct
//! lane and executed on the AV executor. Sources are embedded with
//! `include_str!`, so identities ARE the repository file contents.
//!
//! Oracle discipline (the plan's 同源验收): the Rust `ace-syntax-runtime`
//! executing the SAME versioned grammar program over the SAME frozen inputs
//! is the independent reference — canonical CST texts, decl directories,
//! diagnostics, positions and snapshot identities are compared byte-exact
//! between the two implementations, never copied from the Auto output.
//! Grammar data hexes embedded in `syntax_grammar_data.at` are re-compiled
//! from the repository grammar and verified byte-for-byte on every run.
//!
//! Budget/edit/boundary cases assert the controlled-refusal contracts
//! (resource exhaustion is its own outcome class; illegal sources are
//! refused at the syntax stage with no half-published tree).

use ace_core::source::cst::FrontBudget;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
};
use ace_source_query::modules::packages::{
    assemble_stdlib_aggregates_inputs, compile_assembled_aggregates_inputs, PackageProduct,
};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

pub mod gen1_native_record;
pub mod m4_checked_events;
pub mod m4_generated_replay;
pub mod m4_native;
pub mod m4_profiles;
pub mod m6_ft_adapter;
mod native;
#[cfg(windows)]
pub mod windows_driver_env;

#[cfg(windows)]
pub use native::observe_hir_publication;
pub use native::observe_project_inventory;
pub use native::{hir_schema_source, run_global_hir_admission};
#[cfg(all(windows, feature = "aac-ct-bootstrap"))]
pub use native::{prepare_ct_bootstrap, run_ct_bootstrap_case};
#[cfg(all(windows, feature = "aac-foreign-semantics"))]
pub use native::{run_foreign_type_case, run_semantic_foreign_case};

#[cfg(all(windows, feature = "aac-ct-bootstrap"))]
pub use native::run_instance_ct_case;
pub use native::{
    builtin_source_module, handwritten_semantic_modules, native_command, native_fingerprint,
    native_syntax_modules, run_base_mir_case, run_base_mir_control, run_control_case,
    run_core_hir_case, run_core_hir_project, run_core_hir_sys_project, run_ct_report_case,
    run_domains_case, run_instance_case, run_instance_project, run_meta_case, run_native_case,
    run_native_catalog, run_native_projection, run_resources_case, run_semantic_case,
    run_semantic_project, run_type_case, run_type_project, semantic_fingerprint, semantic_modules,
    DRIVER_EXE, DRIVER_MANIFEST, NATIVE_DRIVER_SOURCE, SEMANTIC_DRIVER_EXE, SEMANTIC_DRIVER_SOURCE,
};

pub const SYNTAX_PROFILES: [&str; 8] = [
    "auto",
    "age-package",
    "packages-ct",
    "packages-modules",
    "text-record-instances",
    "scalar",
    "scheduler",
    "aac",
];

pub const BUDGET: FrontBudget = FrontBudget::WORK_OWNED_64MIB;

// The Auto module set (file name -> embedded source). `syntax_smoke.at` is
// the stage driver; permanent cases consolidate into `syntax_driver.at` as
// their tasks land.
pub const DIGEST_SOURCE: &str = include_str!("../../../aac/support/digest.at");
pub const PAGED_SOURCE: &str = include_str!("../../../aac/support/paged.at");
pub const PAGED_FILE_SOURCE: &str = include_str!("../../../aac/support/paged_file.at");
pub const PROGRAM_SOURCE: &str = include_str!("../../../aac/syntax/syntax_program.at");
pub const LEXER_SOURCE: &str = include_str!("../../../aac/syntax/syntax_lexer.at");
pub const CST_SOURCE: &str = include_str!("../../../aac/syntax/syntax_cst.at");
pub const PARSE_SOURCE: &str = include_str!("../../../aac/syntax/syntax_parse.at");
pub const SNAPSHOT_SOURCE: &str = include_str!("../../../aac/syntax/syntax_snapshot.at");
pub const INCREMENTAL_SOURCE: &str = include_str!("../../../aac/syntax/syntax_incremental.at");
pub const GRAMMAR_DATA_SOURCE: &str = include_str!("../../../aac/syntax/syntax_grammar_data.at");
pub const SYNTAX_FRONTEND: &str = include_str!("../../../aac/syntax/syntax_frontend.at");
const SYNTAX_FSTR: &str = include_str!("../../../aac/syntax/syntax_fstr.at");
const SYNTAX_FORMAT_EDIT: &str = include_str!("../../../aac/syntax/syntax_format_edit.at");
pub const SOURCE_CATALOG: &str = include_str!("../../../aac/source/source_catalog.at");
pub const SOURCE_POSITION: &str = include_str!("../../../aac/source/source_position.at");
pub const SOURCE_AST: &str = include_str!("../../../aac/source/source_ast.at");
pub const SMOKE_SOURCE: &str = include_str!("../../../aac/syntax/syntax_smoke.at");

/// Compile the frozen platform source signatures into ordinary AAC source.
/// The shape word stores arity above the eight borrowed-text parameter bits.
/// Emit a name-keyed lookup as `table` (a dispatcher over two halves) plus
/// `table_first` / `table_rest`. Each half returns -1 when its rows do not
/// match, as the single function did; the dispatcher keeps the table's
/// result. The halves have their own control-flow graphs, so the bridge
/// verifier's ownership analysis bounds each one on its own.
fn split_name_table(table: &str, key: &str, rows: &str) -> String {
    use std::fmt::Write as _;
    let lines: Vec<&str> = rows.lines().collect();
    let mut out = format!("pub fn {table}({key} Str) int {{\n");
    if lines.len() < 8 {
        out.push_str(rows);
        out.push_str("    return -1\n}\n");
        return out;
    }
    let (first, rest) = lines.split_at(lines.len() / 2);
    writeln!(out, "    let early = {table}_first({key}.clone())").expect("write to string");
    writeln!(out, "    if (early >= 0) {{ return early }}").expect("write to string");
    writeln!(out, "    return {table}_rest({key})").expect("write to string");
    out.push_str("}\n");
    for (suffix, half) in [("_first", first), ("_rest", rest)] {
        writeln!(out, "pub fn {table}{suffix}({key} Str) int {{").expect("write to string");
        for line in half {
            out.push_str(line);
            out.push('\n');
        }
        out.push_str("    return -1\n}\n");
    }
    out
}

pub fn platform_signatures_source() -> String {
    use ace_core::source::{platform_io::PLATFORM_SOURCE_OPS, resolve::VT};
    use std::fmt::Write as _;

    // PLAN-1143 T-02B: the two name-keyed tables are emitted as a dispatcher
    // over halves (see `split_name_table`): one function holding every row
    // exceeded the bridge verifier's per-function ownership budget.
    let mut identity = String::new();
    let mut shapes = String::from("pub fn platform_args_word(index int) int {\n");
    let mut symbols = String::from("pub fn platform_symbol(index int) Str {\n");
    let mut categories = String::from("pub fn platform_category(index int) Str {\n");
    let mut capabilities = String::from("pub fn platform_capability(index int) Str {\n");
    let mut limits = String::from("pub fn platform_call_limit(index int) int {\n");
    let mut cap_ids = String::from("pub fn platform_capability_id(index int) int {\n");
    let mut symbol_ids = String::new();
    let mut known_capabilities = std::collections::BTreeMap::new();
    assert!(
        PLATFORM_SOURCE_OPS.len() < 700,
        "platform reference namespace"
    );
    for (index, operation) in PLATFORM_SOURCE_OPS.iter().enumerate() {
        assert_eq!(operation.result, VT::I32);
        assert!(operation.params.len() <= 8);
        let mut mask = 0;
        for (position, lane) in operation.params.iter().enumerate() {
            match lane {
                VT::I32 => {}
                VT::Str => mask |= 1 << position,
                lane => panic!(
                    "{} has unsupported AAC parameter {lane:?}",
                    operation.callee
                ),
            }
        }
        let word = operation.params.len() * 256 + mask;
        writeln!(
            identity,
            "    if (name == {:?}) {{ return {index} }}",
            operation.callee
        )
        .expect("write to string");
        writeln!(shapes, "    if (index == {index}) {{ return {word} }}").expect("write to string");
        let spec = ace_av_core::platform_io::lookup_symbol(operation.symbol)
            .expect("source platform operation has a wire declaration");
        assert_eq!(spec.capability, operation.capability);
        let next_capability = known_capabilities.len();
        let cap_id = known_capabilities
            .entry(spec.capability)
            .or_insert(next_capability);
        writeln!(cap_ids, "    if (index == {index}) {{ return {cap_id} }}")
            .expect("write to string");
        writeln!(
            symbol_ids,
            "    if (symbol == {:?}) {{ return {index} }}",
            spec.symbol
        )
        .expect("write to string");
        writeln!(
            symbols,
            "    if (index == {index}) {{ return {:?} }}",
            spec.symbol
        )
        .expect("write to string");
        writeln!(
            categories,
            "    if (index == {index}) {{ return {:?} }}",
            spec.category
        )
        .expect("write to string");
        writeln!(
            capabilities,
            "    if (index == {index}) {{ return {:?} }}",
            spec.capability
        )
        .expect("write to string");
        writeln!(
            limits,
            "    if (index == {index}) {{ return {} }}",
            spec.max_call_bytes
        )
        .expect("write to string");
    }
    let identity = split_name_table("platform_name_index", "name", &identity);
    shapes.push_str("    return -1\n}\n");
    cap_ids.push_str("    return -1\n}\n");
    let symbol_ids = split_name_table("platform_symbol_index", "symbol", &symbol_ids);
    for strings in [&mut symbols, &mut categories, &mut capabilities] {
        strings.push_str("    return \"\"\n}\n");
    }
    limits.push_str("    return -1\n}\n");
    writeln!(
        limits,
        "pub fn platform_import_limit() int {{ return {} }}",
        ace_av_core::platform_io::MAX_PLATFORM_IMPORTS
    )
    .expect("write to string");
    identity + &shapes + &symbols + &categories + &capabilities + &limits + &cap_ids + &symbol_ids
}

/// The AV file set: all syntax modules + the smoke driver.
pub fn syntax_av_modules() -> Vec<(String, String)> {
    vec![
        ("digest.at".to_string(), DIGEST_SOURCE.to_string()),
        ("paged.at".to_string(), PAGED_SOURCE.to_string()),
        ("paged_file.at".to_string(), PAGED_FILE_SOURCE.to_string()),
        ("syntax_program.at".to_string(), PROGRAM_SOURCE.to_string()),
        ("syntax_lexer.at".to_string(), LEXER_SOURCE.to_string()),
        ("syntax_cst.at".to_string(), CST_SOURCE.to_string()),
        ("syntax_parse.at".to_string(), PARSE_SOURCE.to_string()),
        (
            "syntax_snapshot.at".to_string(),
            SNAPSHOT_SOURCE.to_string(),
        ),
        (
            "syntax_incremental.at".to_string(),
            INCREMENTAL_SOURCE.to_string(),
        ),
        (
            "syntax_grammar_data.at".to_string(),
            GRAMMAR_DATA_SOURCE.to_string(),
        ),
        (
            "syntax_frontend.at".to_string(),
            SYNTAX_FRONTEND.to_string(),
        ),
        ("syntax_fstr.at".to_string(), SYNTAX_FSTR.to_string()),
        (
            "syntax_format_edit.at".to_string(),
            SYNTAX_FORMAT_EDIT.to_string(),
        ),
        ("source_ast.at".to_string(), SOURCE_AST.to_string()),
        (
            "source_position.at".to_string(),
            SOURCE_POSITION.to_string(),
        ),
        ("source_catalog.at".to_string(), SOURCE_CATALOG.to_string()),
        ("syntax_smoke.at".to_string(), SMOKE_SOURCE.to_string()),
    ]
}

static NEXT: AtomicU64 = AtomicU64::new(0);

/// Scratch root: the single plan-artifacts home when set
/// (`AUTO_PLAN_ARTIFACTS`), else the OS temp dir.
pub fn scratch_root() -> PathBuf {
    std::env::var_os("AUTO_PLAN_ARTIFACTS")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
}

pub fn scratch(tag: &str) -> PathBuf {
    let safe: String = tag
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let d = scratch_root().join(format!(
        "aac1046-{safe}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Assemble + compile an explicit file closure on the aggregates lane.
pub fn product_from_files(
    tag: &str,
    files: &[(String, String)],
    entry: &str,
) -> Result<PackageProduct, String> {
    let mut ctx =
        PackageAssemblyContext::new(AssemblyBackend::Av, ProviderChoice::Auto, TargetOs::Windows);
    let inputs = assemble_stdlib_aggregates_inputs(files, entry, &mut ctx)
        .map_err(|e| format!("{tag} assemble: {e}"))?;
    compile_assembled_aggregates_inputs(&inputs, entry, BUDGET, &ctx).map_err(|ds| {
        format!(
            "{tag} compile: {} {} {} @{}..{}",
            ds[0].module,
            ds[0].diagnostic.code,
            ds[0].diagnostic.message,
            ds[0].diagnostic.span.start,
            ds[0].diagnostic.span.end
        )
    })
}

/// Compile + run one generated driver main (`fn main() Str { return
/// <case>() }`) against the AV module set, returning the observed string
/// bytes (byte-exact comparison, never a checksum proxy). `case_use` is the
/// full 3-segment item path (`app.<module>.<fn>`).
pub fn run_case(tag: &str, case_use: &str, call: &str) -> Result<Vec<u8>, String> {
    let budget: u64 = std::env::var("AV_BUDGET")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(AV_MAX_STEPS);
    let main_src = format!("use {case_use}\nfn main() Str {{ return {call} }}");
    let mut files = syntax_av_modules();
    // The in-memory smoke driver has no file I/O. Keep the native driver
    // closure (std.sysplat_win and std.file) and its fingerprint intact.
    files.retain(|(name, _)| name != "paged_file.at" && name != "source_catalog.at");
    files.push(("main.at".to_string(), main_src));
    let product = product_from_files(tag, &files, "app::main")?;
    let dir = scratch(&format!("av-{tag}"));
    let av = ace_av::modules::packages::PackageAvTarget::cold(&dir, &product)
        .map_err(|e| format!("av cold {tag}: {e}"))?;
    let limits = ace_av_core::ExecLimits {
        max_steps: budget,
        wall: std::time::Duration::from_secs(AV_WALL_SECS),
        ..ace_av_core::ExecLimits::default()
    };
    let (out, _trace) =
        ace_av_core::execute_program(&av.current, &limits, &ace_av_core::CancelFlag::default());
    drop(av);
    std::fs::remove_dir_all(dir).map_err(|e| format!("av cleanup {tag}: {e}"))?;
    match out {
        ace_av_core::contract::ExecOutcome::Success {
            value: ace_av_core::contract::Value::Str(h),
            ..
        } => Ok(h.bytes().to_vec()),
        other => Err(format!("av run {tag}: {other:?}")),
    }
}

/// The AV harness budget. The 1045 lane recorded 64M for its digest-sized
/// drivers; the syntax machine is far heavier per parse on the interpreter
/// (measured: ONE scalar-crop parse+decode run lands in the low hundreds of
/// millions of VM instructions; D-1046-02 turned out to be pure cost, not a
/// loop — a two-parse edit case needs ~2B). This is a HARNESS budget only
/// — the 1044-frozen parse resource profile (depth/work bytes) is asserted
/// inside the driver's own budget parameters, not here.
pub const AV_MAX_STEPS: u64 = 4_000_000_000;
pub const AV_WALL_SECS: u64 = 300;
