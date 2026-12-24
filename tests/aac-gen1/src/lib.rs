//! PLAN-1053 T-02 (AC-01/02/03): the whole-subject Gen1 build.
//!
//! `gen1_modules()` is the complete AAC subject tree S — every
//! `experimental/ace/aac/**/*.at` module — assembled as ONE package and
//! compiled by the bound Gen0 toolchain (Rust AC frontend, assembled
//! stdlib/sys lane). The `prepare-gen1` bin lowers the checked product
//! through the shared Auto MIR into per-function COFF and links a real
//! Windows PE against the pinned collections runtime: the Gen1 native AAC
//! executable. A source-bound manifest (whole-tree fingerprint, executable
//! digest, runtime identity, tool identity) is the admission contract the
//! daily tests consume — they never build the executable themselves.
//!
//! Assembly note: `aac/support/driver.at` and `aac/driver/driver.at` share
//! the file stem `driver`. The packages lane binds the module path from the
//! file stem, and nothing in S imports `app.driver`, so the support driver
//! is included under the unique stem `support_driver` (same bytes, distinct
//! module path). `aac/hir/core_hir.at` imports `app.hir_schema_data.*`,
//! which every prior lane synthesizes from the frozen schema files; the
//! same synthesis is reproduced here.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

use ace_source_query::modules::packages::PackageProduct;
use auto_tool_execution::{run_command_capture, ExitKind, TreeScope};

mod boot_oracle;
pub use boot_oracle::expected_boot_reduction;
pub mod certification;
pub mod pe;
pub mod preparation_cache;
pub mod scalar_trap;

/// D4 prepares the Auto compile entry only. The PE boot image belongs to MSVC.
pub const SPARK: bool = cfg!(all(
    target_os = "linux",
    target_arch = "aarch64",
    target_env = "gnu"
));
/// The compiler, worker and bridge are Linux host tools, distinct from the
/// static program checked at link/launch. Bind the machine before trusting
/// even a matching manifest. Loader and dependencies are audited at preparation.
pub fn host_tool_digest(bytes: &[u8]) -> Result<blake3::Hash, String> {
    preparation_cache::host_tool_digest(bytes)
}

pub const GEN1_EXE: &str = "aac1053-gen1.exe";
pub const DRIVER_MANIFEST: &str = "driver.manifest";
pub const GEN1_MAIN_SOURCE: &str = include_str!("../gen1_main.at");
/// The Gen1 compile entry: PLAN-1047's delivered whole-pipeline stage
/// driver (parse→bind→infer→checked HIR→typed MIR, project mode, foreign
/// admission, CT read-set), reused verbatim as the `app::main` of the
/// whole-subject compile executable — the sanctioned stage-driver reuse;
/// the 1053 crate adds the whole-S assembly, native link and identity.
pub const COMPILE_EXE: &str = "aac1053-compile.exe";
pub const COMPILE_MANIFEST: &str = "compile.manifest";
pub const COMPILE_DRIVER_SOURCE: &str = include_str!("../../aac-syntax/semantic_driver.at");
/// The 1051 machine-backend service, part of the Gen1 chain's declared
/// tools: prepare-gen1 copies it into the preparation directory and pins
/// its digest in `tools.manifest` so archive/debug group runners (which
/// remap the test binaries away from the target dir) admit the same
/// service identity.
pub const BRIDGE_EXE: &str = "ace-aac-bridge.exe";
pub const WORKER_EXE: &str = "gen1-worker.exe";
pub const TOOLS_MANIFEST: &str = "tools.manifest";

pub fn native_bridge_route(
    profile: &str,
    capabilities: &[String],
    types: &[ace_av_core::mir::MirType],
) -> Option<(&'static str, ace_aac_bridge::Mode)> {
    use ace_aac_bridge::Mode::{NativeCollections, NativeObjects};
    use ace_av_core::contract::*;
    use ace_av_core::mir::MirType;

    Some(match profile {
        AV_PROFILE => (MIR_SCHEMA, NativeObjects),
        AV_DATA_PROFILE => (MIR_DATA_SCHEMA, NativeObjects),
        AV_OWNED_PROFILE => (MIR_OWNED_SCHEMA, NativeObjects),
        AV_COLLECTIONS_PROFILE => (MIR_COLLECTIONS_SCHEMA, NativeCollections),
        // Scalar Option/Result still use variant slots, even in a closure
        // without collection instructions or an aggregate capability, and
        // unit-returning entries/functions lower through the collections lane.
        AV_CLOSURES_PROFILE
            if capabilities.iter().any(|cap| cap == "av.aggregates/1")
                || types
                    .iter()
                    .any(|ty| matches!(ty, MirType::Variant(_) | MirType::Unit)) =>
        {
            (MIR_CLOSURES_SCHEMA, NativeCollections)
        }
        AV_CLOSURES_PROFILE => (MIR_CLOSURES_SCHEMA, NativeObjects),
        AV_DYNAMIC_PROFILE => (MIR_DYNAMIC_SCHEMA, NativeObjects),
        AV_ENTRY_UNIT_PROFILE => (MIR_ENTRY_UNIT_SCHEMA, NativeObjects),
        AV_HOST_CONSOLE_PROFILE => (MIR_HOST_CONSOLE_SCHEMA, NativeObjects),
        _ => return None,
    })
}

pub fn native_bridge_route_module(
    module: &ace_av_core::mir::MirModule,
) -> Option<(&'static str, ace_aac_bridge::Mode)> {
    native_bridge_route_module_with_cells(module, &[])
}

/// `native_bridge_route_module`, also told the types of the module's cells
/// (indices into `module.types`). The bridge binds the cells after routing, so
/// the worker is the only one that knows them. A cell without a scalar
/// carrier (text, a list) is carried by the collections runtime's cells, so a
/// closures program with one takes the collections lane (PLAN-1142 T-04).
pub fn native_bridge_route_module_with_cells(
    module: &ace_av_core::mir::MirModule,
    cell_types: &[u32],
) -> Option<(&'static str, ace_aac_bridge::Mode)> {
    use ace_aac_bridge::Mode::{NativeCollections, NativeHostedCollections, NativeObjects};
    use ace_av_core::contract::{AV_CLOSURES_PROFILE, AV_COLLECTIONS_PROFILE};
    use ace_av_core::mir::{MirInstr, MirType, Terminator};

    let (schema, mut mode) =
        native_bridge_route(&module.profile, &module.capabilities, &module.types)?;
    if mode == NativeObjects && module.profile == AV_CLOSURES_PROFILE {
        let entry_is_nonscalar = module
            .funcs
            .get(module.entry as usize)
            .and_then(|f| module.sig_of(f.sig))
            .and_then(|sig| module.types.get(sig.result as usize))
            .is_some_and(|ty| matches!(ty, MirType::Str | MirType::List(_)));
        let cap_needs_collections = module.capabilities.iter().any(|cap| {
            cap == ace_av_core::contract::TEXT_CASE_CAPABILITY
                || cap == ace_av_core::contract::GLOBAL_TAKE_CAPABILITY
        });
        let needs_collections = entry_is_nonscalar
            || cap_needs_collections
            || ace_native::sched::module_has_sched_instructions(module)
            || module.funcs.iter().any(|f| {
                f.slots.iter().any(|s| {
                    matches!(
                        module.types.get(s.ty as usize),
                        Some(
                            MirType::Fn(_)
                                | MirType::List(_)
                                | MirType::Variant(_)
                                | MirType::Place(_)
                                | MirType::Closure(_)
                        )
                    )
                }) || f.blocks.iter().any(|b| {
                    matches!(b.term, Terminator::LangFail { .. })
                        || b.instrs.iter().any(|i| {
                            matches!(
                                i,
                                MirInstr::CreateClosure { .. }
                                    | MirInstr::CallClosure { .. }
                                    | MirInstr::EnvGet { .. }
                                    | MirInstr::ListNew { .. }
                                    | MirInstr::VariantPack { .. }
                                    | MirInstr::VariantSwitch { .. }
                                    | MirInstr::VariantGuard { .. }
                                    | MirInstr::VariantProject { .. }
                                    | MirInstr::FieldSet { .. }
                            )
                        })
                })
            });
        if needs_collections {
            mode = NativeCollections;
        }
    }
    if mode == NativeObjects
        && module.profile == AV_CLOSURES_PROFILE
        && cell_types.iter().any(|ty| {
            !matches!(
                module.types.get(*ty as usize),
                Some(
                    MirType::I32
                        | MirType::Bool
                        | MirType::Char
                        | MirType::I8
                        | MirType::U8
                        | MirType::U32
                        | MirType::F32
                        | MirType::I64
                        | MirType::U64
                        | MirType::F64
                )
            )
        })
    {
        mode = NativeCollections;
    }
    if !module.host_imports.is_empty()
        && matches!(
            module.profile.as_str(),
            AV_CLOSURES_PROFILE | AV_COLLECTIONS_PROFILE
        )
        && matches!(mode, NativeCollections | NativeObjects)
    {
        mode = NativeHostedCollections;
    }
    Some((schema, mode))
}

#[cfg(test)]
mod native_route_tests {
    use super::native_bridge_route;
    use ace_aac_bridge::Mode::{NativeCollections, NativeObjects};
    use ace_av_core::contract::{AV_CLOSURES_PROFILE, MIR_CLOSURES_SCHEMA};
    use ace_av_core::mir::{MirType, VariantArm, VariantTypeRef};

    #[test]
    fn routes_closure_variant_without_aggregate_capability() {
        let option = MirType::Variant(VariantTypeRef {
            owner_module: "test".into(),
            name: "Option".into(),
            arms: vec![
                VariantArm {
                    name: "None".into(),
                    payload: None,
                },
                VariantArm {
                    name: "Some".into(),
                    payload: Some(0),
                },
            ],
        });
        assert_eq!(
            native_bridge_route(AV_CLOSURES_PROFILE, &[], &[MirType::I32, option]),
            Some((MIR_CLOSURES_SCHEMA, NativeCollections)),
        );
        assert_eq!(
            native_bridge_route(AV_CLOSURES_PROFILE, &[], &[MirType::I32]),
            Some((MIR_CLOSURES_SCHEMA, NativeObjects)),
        );
    }
}

pub fn native_runtime_libraries(
    runtime: ace_aac_bridge::NativeRuntime,
) -> Result<Vec<PathBuf>, String> {
    use ace_aac_bridge::NativeRuntime;

    let variable = match runtime {
        NativeRuntime::None => return Ok(Vec::new()),
        NativeRuntime::Text => "ACE_AAC_TEXT_LIB",
        NativeRuntime::Collections => "ACE_AAC_COLLECTIONS_LIB",
        NativeRuntime::Scheduler => return Err("unexpected scheduler runtime".into()),
    };
    let library = std::env::var_os(variable)
        .map(PathBuf::from)
        .filter(|path| path.is_absolute() && path.is_file())
        .ok_or_else(|| format!("{variable} must name an absolute runtime library"))?;
    Ok(vec![library])
}

/// The whole subject tree S: (module stem, source bytes). `main.at` is
/// appended per build; `hir_schema_data` is synthesized below.
pub fn gen1_modules() -> Vec<(String, String)> {
    let mut files: Vec<(String, String)> = vec![
        (
            "syntax_cst.at".into(),
            include_str!("../../../aac/syntax/syntax_cst.at").into(),
        ),
        (
            "syntax_format_edit.at".into(),
            include_str!("../../../aac/syntax/syntax_format_edit.at").into(),
        ),
        (
            "syntax_frontend.at".into(),
            include_str!("../../../aac/syntax/syntax_frontend.at").into(),
        ),
        (
            "syntax_fstr.at".into(),
            include_str!("../../../aac/syntax/syntax_fstr.at").into(),
        ),
        (
            "syntax_grammar_data.at".into(),
            include_str!("../../../aac/syntax/syntax_grammar_data.at").into(),
        ),
        (
            "syntax_incremental.at".into(),
            include_str!("../../../aac/syntax/syntax_incremental.at").into(),
        ),
        (
            "syntax_lexer.at".into(),
            include_str!("../../../aac/syntax/syntax_lexer.at").into(),
        ),
        (
            "syntax_parse.at".into(),
            include_str!("../../../aac/syntax/syntax_parse.at").into(),
        ),
        (
            "syntax_program.at".into(),
            include_str!("../../../aac/syntax/syntax_program.at").into(),
        ),
        (
            "syntax_smoke.at".into(),
            include_str!("../../../aac/syntax/syntax_smoke.at").into(),
        ),
        (
            "syntax_snapshot.at".into(),
            include_str!("../../../aac/syntax/syntax_snapshot.at").into(),
        ),
        (
            "source_ast.at".into(),
            include_str!("../../../aac/source/source_ast.at").into(),
        ),
        (
            "source_catalog.at".into(),
            include_str!("../../../aac/source/source_catalog.at").into(),
        ),
        (
            "source_position.at".into(),
            include_str!("../../../aac/source/source_position.at").into(),
        ),
        (
            "binding.at".into(),
            include_str!("../../../aac/semantics/binding.at").into(),
        ),
        (
            "choices.at".into(),
            include_str!("../../../aac/semantics/choices.at").into(),
        ),
        (
            "declarations.at".into(),
            include_str!("../../../aac/semantics/declarations.at").into(),
        ),
        (
            "specs.at".into(),
            include_str!("../../../aac/semantics/specs.at").into(),
        ),
        (
            "ct_bounds.at".into(),
            include_str!("../../../aac/semantics/ct_bounds.at").into(),
        ),
        (
            "ct_expand.at".into(),
            include_str!("../../../aac/semantics/ct_expand.at").into(),
        ),
        (
            "facts_report.at".into(),
            include_str!("../../../aac/semantics/facts_report.at").into(),
        ),
        (
            "float_literal.at".into(),
            include_str!("../../../aac/semantics/float_literal.at").into(),
        ),
        (
            "foreign_contract.at".into(),
            include_str!("../../../aac/semantics/foreign_contract.at").into(),
        ),
        (
            "foreign_json.at".into(),
            include_str!("../../../aac/semantics/foreign_json.at").into(),
        ),
        (
            "initializers.at".into(),
            include_str!("../../../aac/semantics/initializers.at").into(),
        ),
        (
            "nominal_layout.at".into(),
            include_str!("../../../aac/semantics/nominal_layout.at").into(),
        ),
        (
            "numeric_literal.at".into(),
            include_str!("../../../aac/semantics/numeric_literal.at").into(),
        ),
        (
            "patterns.at".into(),
            include_str!("../../../aac/semantics/patterns.at").into(),
        ),
        (
            "semantic_frontend.at".into(),
            include_str!("../../../aac/semantics/semantic_frontend.at").into(),
        ),
        (
            "semantic_tree.at".into(),
            include_str!("../../../aac/semantics/semantic_tree.at").into(),
        ),
        (
            "typecheck.at".into(),
            include_str!("../../../aac/semantics/typecheck.at").into(),
        ),
        (
            "types.at".into(),
            include_str!("../../../aac/semantics/types.at").into(),
        ),
        (
            "control.at".into(),
            include_str!("../../../aac/semantics/control/control.at").into(),
        ),
        (
            "cte.at".into(),
            include_str!("../../../aac/semantics/cte/cte.at").into(),
        ),
        (
            "domains.at".into(),
            include_str!("../../../aac/semantics/domains/domains.at").into(),
        ),
        (
            "domain_rows.at".into(),
            include_str!("../../../aac/semantics/domains/domain_rows.at").into(),
        ),
        (
            "checked_event.at".into(),
            include_str!("../../../aac/hir/checked_event.at").into(),
        ),
        (
            "desugar_gen.at".into(),
            include_str!("../../../aac/semantics/desugar_gen.at").into(),
        ),
        (
            "desugar_sched.at".into(),
            include_str!("../../../aac/semantics/desugar_sched.at").into(),
        ),
        (
            "desugar_source.at".into(),
            include_str!("../../../aac/semantics/desugar_source.at").into(),
        ),
        (
            "instances_core.at".into(),
            include_str!("../../../aac/semantics/instances/instances_core.at").into(),
        ),
        (
            "instances_solve.at".into(),
            include_str!("../../../aac/semantics/instances/instances_solve.at").into(),
        ),
        (
            "instances_expand.at".into(),
            include_str!("../../../aac/semantics/instances/instances_expand.at").into(),
        ),
        (
            "instances_types.at".into(),
            include_str!("../../../aac/semantics/instances/instances_types.at").into(),
        ),
        (
            "instances_methods.at".into(),
            include_str!("../../../aac/semantics/instances/instances_methods.at").into(),
        ),
        (
            "meta.at".into(),
            include_str!("../../../aac/semantics/meta/meta.at").into(),
        ),
        (
            "resources.at".into(),
            include_str!("../../../aac/semantics/resources/resources.at").into(),
        ),
        (
            "core_atom_bound.at".into(),
            include_str!("../../../aac/hir/core_atom_bound.at").into(),
        ),
        (
            "core_globals.at".into(),
            include_str!("../../../aac/hir/core_globals.at").into(),
        ),
        (
            "core_index.at".into(),
            include_str!("../../../aac/support/core_index.at").into(),
        ),
        (
            "paged.at".into(),
            include_str!("../../../aac/support/paged.at").into(),
        ),
        (
            "paged_file.at".into(),
            include_str!("../../../aac/support/paged_file.at").into(),
        ),
        (
            "core_hir.at".into(),
            include_str!("../../../aac/hir/core_hir.at").into(),
        ),
        (
            "core_ops.at".into(),
            include_str!("../../../aac/hir/core_ops.at").into(),
        ),
        (
            "core_records.at".into(),
            include_str!("../../../aac/hir/core_records.at").into(),
        ),
        (
            "base_abc.at".into(),
            include_str!("../../../aac/mir/base_abc.at").into(),
        ),
        (
            "base_ir.at".into(),
            include_str!("../../../aac/mir/base_ir.at").into(),
        ),
        (
            "lower_base.at".into(),
            include_str!("../../../aac/mir/lower_base.at").into(),
        ),
        (
            "verify_base.at".into(),
            include_str!("../../../aac/mir/verify_base.at").into(),
        ),
        (
            "client.at".into(),
            include_str!("../../../aac/host/bridge/client.at").into(),
        ),
        (
            "factory.at".into(),
            include_str!("../../../aac/host/cte-entry/factory.at").into(),
        ),
        (
            "invoke.at".into(),
            include_str!("../../../aac/host/cte-entry/invoke.at").into(),
        ),
        (
            "host_client.at".into(),
            include_str!("../../../aac/host/host_client.at").into(),
        ),
        (
            "host_diag.at".into(),
            include_str!("../../../aac/host/host_diag.at").into(),
        ),
        (
            "host_files.at".into(),
            include_str!("../../../aac/host/host_files.at").into(),
        ),
        (
            "host_main.at".into(),
            include_str!("../../../aac/host/host_main.at").into(),
        ),
        (
            "host_publish.at".into(),
            include_str!("../../../aac/host/host_publish.at").into(),
        ),
        (
            "store.at".into(),
            include_str!("../../../aac/store/store.at").into(),
        ),
        (
            "driver.at".into(),
            include_str!("../../../aac/driver/driver.at").into(),
        ),
        (
            "package.at".into(),
            include_str!("../../../aac/driver/package.at").into(),
        ),
        (
            "query.at".into(),
            include_str!("../../../aac/driver/query.at").into(),
        ),
        (
            "atom_data.at".into(),
            include_str!("../../../aac/support/atom_data.at").into(),
        ),
        (
            "codec.at".into(),
            include_str!("../../../aac/support/codec.at").into(),
        ),
        (
            "digest.at".into(),
            include_str!("../../../aac/support/digest.at").into(),
        ),
        // stem disambiguation, see module header: same bytes, unique path.
        (
            "support_driver.at".into(),
            include_str!("../../../aac/support/driver.at").into(),
        ),
        // crate-local boot reduction helpers (not part of S).
        ("boot_lib.at".into(), include_str!("../boot_lib.at").into()),
        (
            "hir_schema_data.at".into(),
            ace_aac_syntax_conformance::hir_schema_source(),
        ),
        (
            "builtin_source.at".into(),
            ace_aac_syntax_conformance::builtin_source_module(),
        ),
        (
            "platform_data.at".into(),
            ace_aac_syntax_conformance::platform_signatures_source(),
        ),
    ];
    files.sort_by(|a, b| a.0.cmp(&b.0));
    files
}

fn fingerprint_part(hash: &mut blake3::Hasher, value: &[u8]) {
    hash.update(&(value.len() as u64).to_le_bytes());
    hash.update(value);
}

/// Whole-build identity: every module byte, the assembled stdlib/sys bytes,
/// the host stack contract, the boot entry source, the prepare bin source,
/// and the dependency lock.
pub fn gen1_fingerprint() -> blake3::Hash {
    fingerprint_of(GEN1_MAIN_SOURCE, gen1_modules())
}

pub fn compile_fingerprint() -> blake3::Hash {
    fingerprint_of(
        COMPILE_DRIVER_SOURCE,
        ace_aac_syntax_conformance::semantic_modules(),
    )
}

static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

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
        "aac1053-{safe}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// Assemble + compile the whole subject S plus the boot entry on the
/// sys/aggregates lane (Gen0 frontend window — the produced checked module
/// is the authority the native lowering consumes).
pub fn compile_gen1() -> Result<PackageProduct, String> {
    let mut files = gen1_modules();
    files.push(("main.at".to_owned(), GEN1_MAIN_SOURCE.to_owned()));
    product_from("aac1053-gen1", files)
}

/// The compile entry product: PLAN-1047's delivered semantic module set plus
/// its pipeline driver as the entry, emitted on the A2R+rustc lane — the
/// same lane every delivered stage driver (1046/1047) links on.
/// NOTE (T-03 finding): the AC(mn) machine lane cannot currently lower this
/// entry: `core_atom_bound.bind_body`'s closure ownership analysis needs
/// ~34 MiB, above the frozen 16 MiB lowering admission
/// (`MAX_VERIFY_ANALYSIS_BYTES`, contract.rs:290; the 64 MiB tier is gated
/// on the AGE elem-view capability, which this product must not claim). The
/// mn lane has never linked the semantic pipeline (all prior semantic
/// drivers are A2R+rustc exes); the gap is recorded for the T-09 整机
/// combination / Design59 owner. The compiler TOOL riding the A2R emitter
/// keeps every pipeline algorithm in Auto; the programs it compiles still
/// target AC(mn) through the 1051 bridge service.
pub fn compile_gen1_compile() -> Result<PackageProduct, String> {
    use ace_core::source::packages::{
        AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
    };
    use ace_source_query::modules::packages::assemble_stdlib_sys_inputs;

    let mut files = ace_aac_syntax_conformance::semantic_modules();
    files.push(("main.at".to_owned(), COMPILE_DRIVER_SOURCE.to_owned()));
    let mut ctx = PackageAssemblyContext::new(
        AssemblyBackend::A2R,
        ProviderChoice::Auto,
        if SPARK {
            TargetOs::Linux
        } else {
            TargetOs::Windows
        },
    );
    let inputs = assemble_stdlib_sys_inputs(&files, "app::main", &mut ctx)
        .map_err(|e| format!("aac1053-compile assemble: {e}"))?;
    ace_source_query::modules::packages::compile_assembled_aggregates_inputs(
        &inputs,
        "app::main",
        ace_aac_syntax_conformance::BUDGET,
        &ctx,
    )
    .map_err(|ds| {
        format!(
            "aac1053-compile compile: {} {} {} @{}..{}",
            ds[0].module,
            ds[0].diagnostic.code,
            ds[0].diagnostic.message,
            ds[0].diagnostic.span.start,
            ds[0].diagnostic.span.end
        )
    })
}

fn product_from(tag: &str, files: Vec<(String, String)>) -> Result<PackageProduct, String> {
    ace_aac_host_conformance::sys_product_backend(
        tag,
        &files,
        ace_core::source::packages::AssemblyBackend::Ac,
    )
}

fn fingerprint_of(main_source: &str, modules: Vec<(String, String)>) -> blake3::Hash {
    fingerprint_of_ref(main_source, &modules)
}

fn fingerprint_of_ref(main_source: &str, modules: &[(String, String)]) -> blake3::Hash {
    use ace_core::source::packages::{stdlib_assembled_files, stdlib_sys_files};

    let mut hash = blake3::Hasher::new();
    let mut files: Vec<(String, String)> = modules.to_vec();
    files.push(("main.at".to_owned(), main_source.to_owned()));
    files.sort_by(|a, b| a.0.cmp(&b.0));
    for (name, source) in files {
        fingerprint_part(&mut hash, name.as_bytes());
        fingerprint_part(&mut hash, source.as_bytes());
    }
    for (name, source) in stdlib_assembled_files()
        .into_iter()
        .chain(stdlib_sys_files())
    {
        fingerprint_part(&mut hash, name.as_bytes());
        fingerprint_part(&mut hash, source.as_bytes());
    }
    for source in [
        if SPARK {
            "linux-aarch64/a2r/dev/compile-only/v1"
        } else {
            "windows-x64/a2r/dev/stack-16777216/v1"
        },
        include_str!("bin/prepare-gen1.rs"),
        include_str!("../../../Cargo.lock"),
    ] {
        fingerprint_part(&mut hash, source.as_bytes());
    }
    hash.finalize()
}

/// PLAN-1447 preparation options: the legacy single-directory invocation is
/// preserved by `prepare_gen1`; Spark callers may additionally pass an
/// explicit per-tree cache root and a forced cold rebuild.
#[derive(Clone, Debug)]
pub struct PrepareOptions {
    pub output_dir: PathBuf,
    pub cache_dir: Option<PathBuf>,
    pub cold: bool,
    pub incremental_env: Option<PathBuf>,
}

fn resolve_executable(name: &str) -> Result<PathBuf, String> {
    // Keep the invoked file name: rustup's `rustc` shim dispatches on argv[0],
    // so canonicalizing the symlink to `rustup` would change the command.
    let path = Path::new(name);
    if path.components().count() > 1 || path.is_absolute() {
        let absolute = if path.is_absolute() {
            path.to_path_buf()
        } else {
            std::env::current_dir()
                .map_err(|err| format!("resolve executable `{name}`: {err}"))?
                .join(path)
        };
        if absolute.is_file() {
            return Ok(absolute);
        }
        return Err(format!("executable `{name}` was not found"));
    }
    let path_env = std::env::var_os("PATH").unwrap_or_default();
    for dir in std::env::split_paths(&path_env) {
        let absolute_dir = if dir.is_absolute() {
            dir
        } else {
            match std::env::current_dir() {
                Ok(cwd) => cwd.join(dir),
                Err(_) => continue,
            }
        };
        let candidate = absolute_dir.join(name);
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    Err(format!("executable `{name}` was not found on PATH"))
}

fn blake3_file_hex(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|err| format!("read {}: {err}", path.display()))?;
    Ok(blake3::hash(&bytes).to_hex().to_string())
}

struct BuildToolProbe {
    rustc_path: PathBuf,
    rustc_tool_id: String,
    rustc_digest: String,
    host_triple: String,
    linker_path: PathBuf,
    linker_identity: String,
    preparer_path: PathBuf,
    preparer_digest: String,
    children: Vec<serde_json::Value>,
}

/// Probe the actual host tools invoked by the A2R preparation lane: rustc
/// identity (version output + executable digest), the effective linker
/// (`cc` on Spark Linux) identity, and the preparer executable digest.
fn probe_build_tools() -> Result<BuildToolProbe, String> {
    let rustc_name = std::env::var_os("RUSTC")
        .map(|v| v.to_string_lossy().into_owned())
        .unwrap_or_else(|| "rustc".to_owned());
    let rustc_path = resolve_executable(&rustc_name)?;
    let started = std::time::Instant::now();
    let version = Command::new(&rustc_path)
        .arg("-vV")
        .output()
        .map_err(|err| format!("run rustc -vV: {err}"))?;
    if !version.status.success() {
        return Err(format!("read tool identity: {}", version.status));
    }
    let rustc_tool_id = String::from_utf8(version.stdout)
        .map_err(|err| format!("rustc -vV output is not UTF-8: {err}"))?;
    let host_triple = rustc_tool_id
        .lines()
        .find_map(|line| line.strip_prefix("host: "))
        .map(str::to_owned)
        .ok_or("rustc -vV did not report a host triple")?;
    let mut children = vec![serde_json::json!({
        "stage": "identity-probe",
        "program": rustc_path.display().to_string(),
        "args": ["-vV"],
        "status": "success",
        "duration_ms": started.elapsed().as_millis() as u64,
    })];

    // Spark's rustc links host executables with the default `cc` driver.
    // ACE_LINUX_ELF_LINKER belongs to the worker's user-ELF link step and is
    // not the compiler-build linker.
    let linker_name = "cc";
    let linker_path = resolve_executable(linker_name)?;
    let started = std::time::Instant::now();
    let link_version = Command::new(&linker_path)
        .arg("--version")
        .output()
        .map_err(|err| format!("run linker identity probe: {err}"))?;
    if !link_version.status.success() {
        return Err(format!("read linker identity: {}", link_version.status));
    }
    let mut version_text = String::from_utf8_lossy(&link_version.stdout)
        .trim()
        .to_owned();
    if version_text.is_empty() {
        version_text = String::from_utf8_lossy(&link_version.stderr)
            .trim()
            .to_owned();
    }
    children.push(serde_json::json!({
        "stage": "identity-probe",
        "program": linker_path.display().to_string(),
        "args": ["--version"],
        "status": "success",
        "duration_ms": started.elapsed().as_millis() as u64,
    }));
    let preparer_path =
        std::env::current_exe().map_err(|err| format!("locate preparer executable: {err}"))?;
    let (rustc_digest, linker_digest, preparer_digest) = std::thread::scope(|scope| {
        let a = scope.spawn(|| blake3_file_hex(&rustc_path));
        let b = scope.spawn(|| blake3_file_hex(&linker_path));
        let c = scope.spawn(|| blake3_file_hex(&preparer_path));
        (a.join(), b.join(), c.join())
    });
    let rustc_digest = rustc_digest
        .map_err(|_| "rustc digest thread panicked".to_owned())??;
    let linker_digest = linker_digest
        .map_err(|_| "linker digest thread panicked".to_owned())??;
    let preparer_digest = preparer_digest
        .map_err(|_| "preparer digest thread panicked".to_owned())??;
    let linker_version_line = version_text.replace(['\r', '\n'], " ");
    let linker_identity = format!("{linker_name}|{}|{linker_digest}", linker_version_line.trim());
    Ok(BuildToolProbe {
        rustc_path,
        rustc_tool_id,
        rustc_digest,
        host_triple,
        linker_path,
        linker_identity,
        preparer_path,
        preparer_digest,
        children,
    })
}

/// Resolve the explicit cache root / legacy incremental environment into one
/// effective incremental policy and record the decision in `notes`.
fn resolve_incremental_policy(
    options: &PrepareOptions,
    rustc_key_identity: &str,
    target: &str,
    codegen_args: &[String],
    tree_identity: &str,
    notes: &mut Vec<String>,
) -> Result<preparation_cache::IncrementalPolicy, String> {
    if let Some(cache) = &options.cache_dir {
        if !cache.is_absolute() {
            return Err("--cache-dir must be absolute".into());
        }
        let incr_root = cache.join("incr");
        std::fs::create_dir_all(&incr_root).map_err(|err| {
            format!(
                "create cache incremental root {}: {err}",
                incr_root.display()
            )
        })?;
        let canon_incr = std::fs::canonicalize(&incr_root)
            .map_err(|err| format!("resolve cache incremental root: {err}"))?;
        if let Some(env_dir) = &options.incremental_env {
            if !env_dir.is_absolute() {
                return Err(format!(
                    "conflicting incremental directories: ACE_PREPARE_GEN1_RUSTC_INCR={} is not absolute; --cache-dir owns {}",
                    env_dir.display(),
                    canon_incr.display()
                ));
            }
            let canon_env = std::fs::canonicalize(env_dir).map_err(|err| {
                format!(
                    "conflicting incremental directories: ACE_PREPARE_GEN1_RUSTC_INCR={} cannot be confirmed as {}: {err}",
                    env_dir.display(),
                    canon_incr.display()
                )
            })?;
            if canon_env != canon_incr {
                return Err(format!(
                    "conflicting incremental directories: ACE_PREPARE_GEN1_RUSTC_INCR={} differs from effective cache incremental root {}; omit the env var or point it at {}",
                    env_dir.display(),
                    canon_incr.display(),
                    canon_incr.display()
                ));
            }
            notes.push(format!(
                "ACE_PREPARE_GEN1_RUSTC_INCR={} accepted and resolved to the cache-owned isolated incremental root {}",
                env_dir.display(),
                canon_incr.display()
            ));
        }
        if options.cold {
            notes.push(
                "forced cold build: cache hit ignored and shared rustc incremental directory disabled for this round"
                    .into(),
            );
            Ok(preparation_cache::IncrementalPolicy::Disabled)
        } else {
            let iso = preparation_cache::incremental_key(
                rustc_key_identity,
                target,
                codegen_args,
                tree_identity,
            );
            notes.push(format!(
                "incremental isolation key {} under {} (tree {})",
                iso,
                incr_root.display(),
                tree_identity
            ));
            Ok(preparation_cache::IncrementalPolicy::CacheIsolated {
                root: incr_root,
                isolation_key: iso,
            })
        }
    } else if options.cold {
        notes.push(
            "forced cold build without cache: rustc incremental directory disabled for this round"
                .into(),
        );
        Ok(preparation_cache::IncrementalPolicy::Disabled)
    } else {
        match &options.incremental_env {
            Some(dir) if dir.is_absolute() => {
                notes.push(format!(
                    "legacy ACE_PREPARE_GEN1_RUSTC_INCR={} used directly (new round directory unchanged)",
                    dir.display()
                ));
                Ok(preparation_cache::IncrementalPolicy::LegacyDirect(dir.clone()))
            }
            Some(dir) => {
                notes.push(format!(
                    "legacy ACE_PREPARE_GEN1_RUSTC_INCR={} ignored because it is not absolute",
                    dir.display()
                ));
                Ok(preparation_cache::IncrementalPolicy::Disabled)
            }
            None => {
                notes.push("no incremental directory; cold compile".into());
                Ok(preparation_cache::IncrementalPolicy::Disabled)
            }
        }
    }
}

/// PLAN-1447 cached entry for the Spark compile-only lane.
pub fn prepare_gen1_with_options(
    options: &PrepareOptions,
    runtime: &Path,
) -> Result<preparation_cache::PrepareReport, Box<dyn std::error::Error>> {
    let compile_only = std::env::var("ACE_PREPARE_GEN1_COMPILE_ONLY")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    if SPARK && !compile_only {
        return Err("Spark requires ACE_PREPARE_GEN1_COMPILE_ONLY=1 (PE boot is MSVC only)".into());
    }
    if !SPARK {
        if options.cache_dir.is_some() || options.cold {
            return Err(
                "explicit preparation cache and forced cold build are implemented for the Spark compile-only lane"
                    .into(),
            );
        }
        let exe = legacy_prepare_gen1(&options.output_dir, runtime)?;
        let receipt = serde_json::json!({
            "schema": "aac-gen1-preparation/1",
            "cache_hit": false,
            "cache_scope": "legacy-non-spark",
        });
        return Ok(preparation_cache::PrepareReport {
            exe,
            key: String::new(),
            cache_hit: false,
            timings: preparation_cache::StageTimings::default(),
            receipt,
        });
    }

    let identity_started = std::time::Instant::now();
    let (runtime_identity, probe) = std::thread::scope(|scope| {
        let runtime_handle =
            scope.spawn(|| ace_native::collections_runtime::file_hash(runtime));
        let probe_result = probe_build_tools();
        (runtime_handle.join(), probe_result)
    });
    let runtime_identity = runtime_identity
        .map_err(|_| "runtime identity thread panicked".to_owned())??;
    let probe = probe?;
    let mut notes: Vec<String> = vec![format!(
        "probed rustc {} and linker {}; preparer {}; dedicated tree {}",
        probe.rustc_path.display(),
        probe.linker_path.display(),
        probe.preparer_path.display(),
        std::fs::canonicalize(env!("CARGO_MANIFEST_DIR"))
            .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
            .display()
    )];
    let mut codegen_args: Vec<String> = vec!["--edition".into(), "2021".into()];
    codegen_args.extend(
        [
            "-C",
            "debug-assertions=yes",
            "-C",
            "overflow-checks=yes",
        ]
        .iter()
        .map(|s| (*s).to_owned()),
    );
    let modules = ace_aac_syntax_conformance::semantic_modules();
    let stdlib: Vec<(String, String)> =
        ace_core::source::packages::stdlib_assembled_files()
            .into_iter()
            .chain(ace_core::source::packages::stdlib_sys_files())
            .collect();
    let lockfile = include_str!("../../../Cargo.lock").to_owned();
    let fingerprint = fingerprint_of_ref(COMPILE_DRIVER_SOURCE, &modules).to_hex().to_string();
    let target = format!(
        "{}|os={}|arch={}|endian={}",
        probe.host_triple,
        std::env::consts::OS,
        std::env::consts::ARCH,
        if cfg!(target_endian = "little") {
            "little"
        } else {
            "big"
        }
    );
    let tree_root = std::fs::canonicalize(env!("CARGO_MANIFEST_DIR"))
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    let tree_identity = tree_root.display().to_string();
    let rustc_key_identity = format!(
        "{}\n{}",
        probe.rustc_tool_id.trim_end(),
        probe.rustc_digest
    );

    let incremental = resolve_incremental_policy(
        options,
        &rustc_key_identity,
        &target,
        &codegen_args,
        &tree_identity,
        &mut notes,
    )?;

    let preparer_dir = probe.preparer_path.parent().map(Path::to_path_buf);
    let bridge_source = std::env::var_os("ACE_AAC1053_BRIDGE")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute() && p.is_file())
        .or_else(|| {
            preparer_dir
                .as_ref()
                .map(|d| d.join(BRIDGE_EXE))
                .filter(|p| p.is_file())
        })
        .ok_or("set ACE_AAC1053_BRIDGE to the built bridge")?;
    let worker_source = std::env::var_os("ACE_AAC1053_WORKER")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute() && p.is_file())
        .or_else(|| {
            preparer_dir
                .as_ref()
                .map(|d| d.join(WORKER_EXE))
                .filter(|p| p.is_file())
        })
        .ok_or("build gen1-worker and set ACE_AAC1053_WORKER (or keep it in this target dir)")?;

    let key_inputs = preparation_cache::KeyInputs {
        purpose: preparation_cache::PURPOSE_A2R_COMPILE_ENTRY.to_owned(),
        backend: preparation_cache::BACKEND_A2R.to_owned(),
        target: target.clone(),
        provider: "auto".to_owned(),
        owner: "app::main".to_owned(),
        budget: format!("{:?}", ace_aac_syntax_conformance::BUDGET),
        quota: 64 << 20,
        modules,
        driver: COMPILE_DRIVER_SOURCE.to_owned(),
        stdlib,
        lockfile,
        preparer_digest: probe.preparer_digest.clone(),
        compiler_fingerprint: fingerprint.clone(),
        a2r_schema: ace_a2x_store::modules::packages::PKG_A2X_SCHEMA.to_owned(),
        rust_provider: format!(
            "{:?}|{}",
            ace_a2x_rust::target::TargetProfile::v1(),
            ace_a2x_rust::RUST_PRINT_VERSION
        ),
        rust_print_version: ace_a2x_rust::RUST_PRINT_VERSION.to_owned(),
        rustc_identity: probe.rustc_tool_id.trim_end().to_owned(),
        rustc_digest: probe.rustc_digest.clone(),
        rustc_args: codegen_args.clone(),
        linker_identity: probe.linker_identity.clone(),
        runtime_identity: runtime_identity.clone(),
        format_version: preparation_cache::CACHE_FORMAT.to_owned(),
    };
    let identity_ms = identity_started.elapsed().as_millis();
    let rustc_path = probe.rustc_path.clone();
    let request = preparation_cache::PrepareRequest {
        output_dir: options.output_dir.clone(),
        cache_root: options.cache_dir.clone(),
        force_cold: options.cold,
        key_inputs,
        fingerprint,
        runtime_identity,
        tool_identity: probe.rustc_tool_id.clone(),
        rustc_identity_digest: probe.rustc_digest.clone(),
        linker_identity: probe.linker_identity.clone(),
        codegen_args: codegen_args.clone(),
        incremental,
        bridge_source,
        worker_source,
        compile_exe_name: COMPILE_EXE.to_owned(),
        compile_manifest_name: COMPILE_MANIFEST.to_owned(),
        tools_manifest_name: TOOLS_MANIFEST.to_owned(),
        bridge_exe_name: BRIDGE_EXE.to_owned(),
        worker_exe_name: WORKER_EXE.to_owned(),
        identity_ms,
        notes,
        identity_children: probe.children.clone(),
    };

    let build = move |ctx: &mut preparation_cache::BuildContext<'_>| -> Result<(), String> {
        let check_started = std::time::Instant::now();
        let product = compile_gen1_compile().map_err(|err| {
            format!("compile-only Gen1 compile_gen1_compile failed: {err}")
        })?;
        ctx.timings.gen0_check_ms += check_started.elapsed().as_millis();
        ctx.children.push(serde_json::json!({
            "stage": "gen0-check",
            "note": "assemble_stdlib_sys_inputs + compile_assembled_aggregates_inputs",
            "status": "success",
            "duration_ms": check_started.elapsed().as_millis() as u64,
        }));

        let emit_started = std::time::Instant::now();
        std::fs::create_dir_all(&ctx.generated_dir)
            .map_err(|err| format!("create generated directory {}: {err}", ctx.generated_dir.display()))?;
        let target = ace_a2x_store::modules::packages::PackageA2xTarget::cold_aggregates(
            &ctx.store_dir,
            "aac1053-compile",
            "app",
            64 << 20,
            ace_a2x_rust::RustTargetProvider::v1(),
            &product,
        )
        .map_err(|err| format!("emit aac1053-compile: {err:?}"))?;
        for (path, source) in &target.current.files {
            std::fs::write(ctx.generated_dir.join(path), source)
                .map_err(|err| format!("write generated source {}: {err}", path))?;
        }
        ctx.timings.a2r_emit_ms += emit_started.elapsed().as_millis();
        ctx.children.push(serde_json::json!({
            "stage": "a2r-emit",
            "note": "PackageA2xTarget::cold_aggregates + generated file write",
            "files": target.current.files.len(),
            "status": "success",
            "duration_ms": emit_started.elapsed().as_millis() as u64,
        }));

        let rustc_started = std::time::Instant::now();
        let output = Command::new(&rustc_path)
            .args(&ctx.actual_rustc_args)
            .arg("main.rs")
            .arg("-o")
            .arg(&ctx.compiler_path)
            .current_dir(&ctx.generated_dir)
            .output()
            .map_err(|err| format!("run compile-entry rustc: {err}"))?;
        std::fs::write(ctx.staging_dir.join("rustc-compile.log"), &output.stderr)
            .map_err(|err| format!("write rustc log: {err}"))?;
        if !output.status.success() {
            return Err(format!("compile-entry rustc failed: {}", output.status));
        }
        ctx.timings.rustc_link_ms += rustc_started.elapsed().as_millis();
        ctx.children.push(serde_json::json!({
            "stage": "rustc-link",
            "program": rustc_path.display().to_string(),
            "args": ctx.actual_rustc_args,
            "cwd": "generated-compile",
            "source": "main.rs",
            "output": ctx.compiler_path.file_name().and_then(|s| s.to_str()).unwrap_or(""),
            "status": "success",
            "duration_ms": rustc_started.elapsed().as_millis() as u64,
        }));
        Ok(())
    };

    let report = preparation_cache::prepare_with_cache(&request, build)
        .map_err(|err| format!("compile-only prepare_gen1 failed: {err}"))?;
    Ok(report)
}

/// Build the Gen1 native executables into `root` and write their identity
/// manifests: the whole-subject boot exe and the whole-subject compile
/// exe (1047 pipeline driver entry). `runtime` is the pinned
/// collections-runtime library (`ACE_AAC_COLLECTIONS_LIB`).
pub fn prepare_gen1(root: &Path, runtime: &Path) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let incremental_env = std::env::var("ACE_PREPARE_GEN1_RUSTC_INCR")
        .ok()
        .map(PathBuf::from);
    let options = PrepareOptions {
        output_dir: root.to_path_buf(),
        cache_dir: None,
        cold: false,
        incremental_env,
    };
    let report = prepare_gen1_with_options(&options, runtime)?;
    Ok(report.exe)
}

/// Legacy single-directory preparation entry (kept for non-Spark hosts and
/// the original command without explicit cache options).
fn legacy_prepare_gen1(root: &Path, runtime: &Path) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let runtime_identity = ace_native::collections_runtime::file_hash(runtime)?;
    std::fs::create_dir(root)?;
    let tool = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
        .arg("-vV")
        .output()?;
    if !tool.status.success() {
        return Err(format!("read tool identity: {}", tool.status).into());
    }
    let tool_id = String::from_utf8(tool.stdout)?;

    let compile_only = std::env::var("ACE_PREPARE_GEN1_COMPILE_ONLY")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    if SPARK && !compile_only {
        return Err("Spark requires ACE_PREPARE_GEN1_COMPILE_ONLY=1 (PE boot is MSVC only)".into());
    }
    let exe = root.join(GEN1_EXE);
    if !compile_only {
        let product = compile_gen1().map_err(|e| format!("compile whole AAC subject S: {e}"))?;
        let built = ace_native::driver::MnDriver::ephemeral()
            .build_hosted_collections_checked(
                &product.compiled.checked,
                "d_main",
                &root.join("build"),
                runtime,
                &runtime_identity,
                1053,
            )
            .map_err(|e| format!("link Gen1 native AAC: {e:?}"))?;
        std::fs::copy(&built.exe_path, &exe)?;
        let manifest = format!(
            "{}\n{}\n{}\n{}",
            fingerprint_of(GEN1_MAIN_SOURCE, gen1_modules()),
            blake3::hash(&std::fs::read(&exe)?),
            runtime_identity,
            tool_id,
        );
        std::fs::write(root.join(DRIVER_MANIFEST), manifest)?;
    }

    let compile = match compile_gen1_compile() {
        Ok(product) => Some(product),
        Err(err) => {
            if compile_only {
                return Err(format!("compile-only Gen1 compile_gen1_compile failed: {err}").into());
            }
            // Named, non-silent degradation: the shared A2R emitter
            // currently rejects the AAC pipeline set (see the function's
            // NOTE and PLAN-1053 §10). The boot exe and its manifest are
            // already prepared; the compile manifest is withheld so
            // `prepared_compile` refuses with a named preparation failure
            // instead of admitting a stale tool.
            eprintln!("aac1053-compile preparation SKIPPED (named external blocker): {err}");
            None
        }
    };
    if let Some(compile) = compile {
        let compile_prep: Result<(), Box<dyn std::error::Error>> = (|| {
            // A2R emit + host rustc link — the delivered stage-driver lane (the
            // AC(mn) lane cannot lower this entry within the frozen admission
            // budget; see the function's NOTE).
            let generated = root.join("generated-compile");
            std::fs::create_dir(&generated)?;
            let target = ace_a2x_store::modules::packages::PackageA2xTarget::cold_aggregates(
                &root.join("store-compile"),
                "aac1053-compile",
                "app",
                // This is the A2R driver's build store quota. The paged front end
                // and collections lowering together exceed 16 MiB of fragments.
                64 << 20,
                ace_a2x_rust::RustTargetProvider::v1(),
                &compile,
            )
            .map_err(|e| format!("emit aac1053-compile: {e:?}"))?;
            for (path, source) in &target.current.files {
                std::fs::write(generated.join(path), source)?;
            }
            let cexe = root.join(COMPILE_EXE);
            // The whole subject can exhaust the stage deadline in rustc's default
            // unoptimized build. Keep debug assertions and overflow checks in the
            // A2R runtime while optimizing the compiler's execution.
            let incr_flag = std::env::var("ACE_PREPARE_GEN1_RUSTC_INCR")
                .ok()
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .map(|p| {
                    let _ = std::fs::create_dir_all(&p);
                    format!("incremental={}", p.display())
                });
            let mut rustc_args = vec!["--edition", "2021"];
            if !SPARK {
                rustc_args.extend(["-C", "link-arg=/STACK:16777216", "-C", "opt-level=1"]);
            }
            rustc_args.extend(["-C", "debug-assertions=yes", "-C", "overflow-checks=yes"]);
            if let Some(ref flag) = incr_flag {
                rustc_args.push("-C");
                rustc_args.push(flag.as_str());
            }
            let output = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()))
                .args(&rustc_args)
                .arg("main.rs")
                .arg("-o")
                .arg(&cexe)
                .current_dir(&generated)
                .output()?;
            std::fs::write(root.join("rustc-compile.log"), &output.stderr)?;
            if !output.status.success() {
                return Err(format!("compile-entry rustc failed: {}", output.status).into());
            }
            let cmanifest = format!(
                "{}\n{}\n{}\n{}\nrustc_args={}\n",
                compile_fingerprint(),
                host_tool_digest(&std::fs::read(&cexe)?)?,
                runtime_identity,
                tool_id.trim_end(),
                rustc_args.join(" "),
            );
            std::fs::write(root.join(COMPILE_MANIFEST), cmanifest)?;

            // The declared machine-backend service, pinned alongside the exes so
            // archive/remap group runners admit the same tool identity.
            let bridge_src = std::env::var_os("ACE_AAC1053_BRIDGE")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute() && p.is_file())
                .or_else(|| {
                    std::env::current_exe()
                        .ok()
                        .and_then(|p| p.parent().map(|d| d.join(BRIDGE_EXE)))
                        .filter(|p| p.is_file())
                })
                .ok_or("set ACE_AAC1053_BRIDGE to the built bridge")?;
            std::fs::copy(&bridge_src, root.join(BRIDGE_EXE))?;
            // The bounded corpus worker is part of the declared tool set: pin its
            // digest too so a parent-side adapter can refuse a substituted or
            // tampered worker (the fake-pass control).
            let worker_src = std::env::var_os("ACE_AAC1053_WORKER")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute() && p.is_file())
                .or_else(|| {
                    std::env::current_exe()
                        .ok()
                        .and_then(|p| p.parent().map(|d| d.join(WORKER_EXE)))
                        .filter(|p| p.is_file())
                })
                .ok_or(
                    "build gen1-worker and set ACE_AAC1053_WORKER (or keep it in this target dir)",
                )?;
            std::fs::copy(&worker_src, root.join(WORKER_EXE))?;
            let tools_manifest = format!(
                "ace-aac-bridge\n{}\n{}\ngen1-worker\n{}\n{}",
                host_tool_digest(&std::fs::read(root.join(BRIDGE_EXE))?)?,
                bridge_src.display(),
                host_tool_digest(&std::fs::read(root.join(WORKER_EXE))?)?,
                worker_src.display(),
            );
            std::fs::write(root.join(TOOLS_MANIFEST), tools_manifest)?;
            if !SPARK {
                scalar_trap::prepare(root)?;
            }
            Ok(())
        })();
        if let Err(err) = compile_prep {
            let _ = std::fs::remove_file(root.join(COMPILE_MANIFEST));
            let _ = std::fs::remove_file(root.join(COMPILE_EXE));
            if compile_only {
                return Err(format!("compile-only prepare_gen1 failed: {err}").into());
            }
            eprintln!("aac1053-compile preparation SKIPPED (named external blocker): {err}");
        }
    }
    if compile_only {
        return Ok(root.join(COMPILE_EXE));
    }
    Ok(exe)
}

fn admit(
    cache: &'static OnceLock<Result<PathBuf, String>>,
    env: &str,
    manifest: &str,
    executable: &str,
    fingerprint: fn() -> blake3::Hash,
) -> Result<&'static Path, String> {
    cache
        .get_or_init(|| {
            let root = PathBuf::from(
                std::env::var_os(env)
                    .ok_or_else(|| format!("prepare the Gen1 exe (prepare-gen1) and set {env}"))?,
            );
            if !root.is_absolute() {
                return Err(format!("{env} must be an absolute preparation directory"));
            }
            admit_manifest(&root, manifest, executable, fingerprint())
        })
        .as_deref()
        .map_err(Clone::clone)
}

fn admit_manifest(
    root: &Path,
    manifest: &str,
    executable: &str,
    fingerprint: blake3::Hash,
) -> Result<PathBuf, String> {
    let text = std::fs::read_to_string(root.join(manifest))
        .map_err(|err| format!("read Gen1 manifest: {err}"))?;
    let parsed = preparation_cache::parse_compile_manifest(&text)
        .map_err(|err| format!("Gen1 manifest: {err}"))?;
    let expected = fingerprint.to_hex();
    if parsed.fingerprint != expected.as_str() {
        return Err("Gen1 preparation is stale (source fingerprint differs)".into());
    }
    if let Some(format) = &parsed.format {
        if format != preparation_cache::COMPILE_MANIFEST_FORMAT {
            return Err(format!("unsupported Gen1 manifest format `{format}`"));
        }
    }
    if let Some(purpose) = &parsed.purpose {
        if purpose != preparation_cache::PURPOSE_A2R_COMPILE_ENTRY {
            return Err(format!("unexpected Gen1 manifest purpose `{purpose}`"));
        }
    }
    if let Some(backend) = &parsed.backend {
        if backend != preparation_cache::BACKEND_A2R {
            return Err(format!("unexpected Gen1 manifest backend `{backend}`"));
        }
    }
    let exe = root.join(executable);
    let bytes = std::fs::read(&exe).map_err(|err| format!("read Gen1 executable: {err}"))?;
    if parsed.digest != host_tool_digest(&bytes)?.to_hex().to_string() {
        return Err("Gen1 executable digest differs from preparation".into());
    }
    Ok(exe)
}

pub fn admit_compile_from(root: &Path) -> Result<PathBuf, String> {
    if !root.is_absolute() {
        return Err("parent preparation directory must be absolute".into());
    }
    admit_manifest(root, COMPILE_MANIFEST, COMPILE_EXE, compile_fingerprint())
}

/// Admit the prepared bounded corpus worker (digest-pinned in
/// `TOOLS_MANIFEST`) — the parent-side fake-worker control.
pub fn prepared_worker() -> Result<&'static Path, String> {
    PREPARED_WORKER
        .get_or_init(|| {
            let root = PathBuf::from(
                std::env::var_os("AAC1053_GEN1_DIR")
                    .ok_or("prepare the Gen1 exe (prepare-gen1) and set AAC1053_GEN1_DIR")?,
            );
            if !root.is_absolute() {
                return Err("AAC1053_GEN1_DIR must be an absolute preparation directory".into());
            }
            let text = std::fs::read_to_string(root.join(TOOLS_MANIFEST))
                .map_err(|err| format!("read tools manifest: {err}"))?;
            preparation_cache::parse_tools_manifest(&text)
                .map_err(|err| format!("tools manifest: {err}"))?;
            let mut fields = text.lines();
            if fields.next() != Some("ace-aac-bridge") {
                return Err("tools manifest does not declare ace-aac-bridge".into());
            }
            let _bridge_digest = fields.next();
            let _bridge_src = fields.next();
            if fields.next() != Some("gen1-worker") {
                return Err("tools manifest does not declare gen1-worker".into());
            }
            let exe = root.join(WORKER_EXE);
            let bytes =
                std::fs::read(&exe).map_err(|err| format!("read worker executable: {err}"))?;
            if fields.next() != Some(host_tool_digest(&bytes)?.to_hex().as_str()) {
                return Err("worker executable digest differs from preparation".into());
            }
            Ok(exe)
        })
        .as_deref()
        .map_err(Clone::clone)
}

static PREPARED_WORKER: OnceLock<Result<PathBuf, String>> = OnceLock::new();

static PREPARED_COMPILE: OnceLock<Result<PathBuf, String>> = OnceLock::new();
static PREPARED_BRIDGE: OnceLock<Result<PathBuf, String>> = OnceLock::new();

/// Admit the prepared machine-backend service (see `TOOLS_MANIFEST`).
pub fn prepared_bridge() -> Result<&'static Path, String> {
    PREPARED_BRIDGE
        .get_or_init(|| {
            let root = PathBuf::from(
                std::env::var_os("AAC1053_GEN1_DIR")
                    .ok_or("prepare the Gen1 exe (prepare-gen1) and set AAC1053_GEN1_DIR")?,
            );
            if !root.is_absolute() {
                return Err("AAC1053_GEN1_DIR must be an absolute preparation directory".into());
            }
            let text = std::fs::read_to_string(root.join(TOOLS_MANIFEST))
                .map_err(|err| format!("read tools manifest: {err}"))?;
            preparation_cache::parse_tools_manifest(&text)
                .map_err(|err| format!("tools manifest: {err}"))?;
            let mut fields = text.lines();
            if fields.next() != Some("ace-aac-bridge") {
                return Err("tools manifest does not declare ace-aac-bridge".into());
            }
            let exe = root.join(BRIDGE_EXE);
            let bytes =
                std::fs::read(&exe).map_err(|err| format!("read bridge executable: {err}"))?;
            if fields.next() != Some(host_tool_digest(&bytes)?.to_hex().as_str()) {
                return Err("bridge executable digest differs from preparation".into());
            }
            Ok(exe)
        })
        .as_deref()
        .map_err(Clone::clone)
}

/// Admit the prepared whole-subject COMPILE executable (same contract as
/// the boot exe, separate manifest).
pub fn prepared_compile() -> Result<&'static Path, String> {
    admit(
        &PREPARED_COMPILE,
        "AAC1053_GEN1_DIR",
        COMPILE_MANIFEST,
        COMPILE_EXE,
        compile_fingerprint,
    )
}

/// Run the Gen1 compile entry once over `input` in the given HIR mode
/// ("verify" | "mir" | ...), returning the report text and, for "mir", the
/// emitted ABC bytes (written to `abc_path` when provided).
pub fn run_compile_case(
    exe: &Path,
    input: &Path,
    output: &Path,
    hir_mode: &str,
    abc_path: Option<&Path>,
) -> Result<(String, Option<Vec<u8>>), String> {
    let started = std::time::Instant::now();
    let mut cmd = Command::new(exe);
    cmd.current_dir(input.parent().expect("input parent"))
        .env("A2X_RT_BUDGET", "33554432")
        .env("AAC1047_INPUT", input)
        .env("AAC1047_OUTPUT", output)
        .env("AAC1047_TYPED", "1")
        .env("AAC1047_HIR", hir_mode)
        .env_remove("AAC1047_PROJECT")
        .env_remove("AAC1047_STEPS")
        .env_remove("AAC1047_ARTIFACT")
        .env_remove("AAC1047_STAGED")
        .env_remove("AAC1047_FOREIGN_PATH")
        .env_remove("AAC1047_FOREIGN_AUTHORITY");
    if let Some(abc) = abc_path {
        cmd.env("AAC1055_ABC", abc);
    }
    let run = run_command_capture(
        cmd,
        TreeScope::ProcessTree,
        Some(std::time::Duration::from_secs(8)),
    )
    .map_err(|err| format!("run Gen1 compile: {err}"))?;
    if !matches!(run.kind, ExitKind::Success) {
        return Err(format!(
            "Gen1 compile: {:?} {}",
            run.kind,
            run.stderr_lossy().unwrap_or_default()
        ));
    }
    if started.elapsed().as_secs() > 8 {
        return Err("Gen1 compile exceeded its 8s budget".into());
    }
    let report = std::fs::read_to_string(output).map_err(|err| {
        let stdout = run.stdout_lossy().unwrap_or_default();
        let stderr = run.stderr_lossy().unwrap_or_default();
        format!(
            "read compile report: {err}; stdout={:?}; stderr={:?}",
            stdout.trim(),
            stderr.trim()
        )
    })?;
    // A missing ABC closure is a first-class observation (the pipeline
    // refused before the backend, report in hand), not an IO error.
    let abc = abc_path
        .map(|path| match std::fs::read(path) {
            Ok(bytes) => Ok(Some(bytes)),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(err) => Err(format!("read ABC bytes: {err}")),
        })
        .transpose()?
        .flatten();
    Ok((report, abc))
}

static PREPARED: OnceLock<Result<PathBuf, String>> = OnceLock::new();

/// Admit the prepared Gen1 executable: environment-provided absolute
/// preparation directory, manifest fingerprint and executable digest must
/// match the current source identity (a stale preparation is a named
/// refusal, never a silent rebuild).
pub fn prepared_gen1() -> Result<&'static Path, String> {
    PREPARED
        .get_or_init(|| {
            let root = PathBuf::from(
                std::env::var_os("AAC1053_GEN1_DIR")
                    .ok_or("prepare the Gen1 AAC exe (prepare-gen1) and set AAC1053_GEN1_DIR")?,
            );
            if !root.is_absolute() {
                return Err("AAC1053_GEN1_DIR must be an absolute preparation directory".into());
            }
            let text = std::fs::read_to_string(root.join(DRIVER_MANIFEST))
                .map_err(|err| format!("read Gen1 manifest: {err}"))?;
            let mut fields = text.lines();
            let expected = gen1_fingerprint().to_hex();
            if fields.next() != Some(expected.as_str()) {
                return Err("Gen1 preparation is stale (source fingerprint differs)".into());
            }
            let exe = root.join(GEN1_EXE);
            let bytes =
                std::fs::read(&exe).map_err(|err| format!("read Gen1 executable: {err}"))?;
            if fields.next() != Some(host_tool_digest(&bytes)?.to_hex().as_str()) {
                return Err("Gen1 executable digest differs from preparation".into());
            }
            Ok(exe)
        })
        .as_deref()
        .map_err(Clone::clone)
}

/// Run the Gen1 executable once and return its exit code (the boot
/// reduction). An 8-second process-tree budget bounds the run.
pub fn run_gen1_boot(exe: &Path) -> Result<i32, String> {
    let mut cmd = Command::new(exe);
    cmd.env("A2X_RT_BUDGET", "33554432");
    let run = run_command_capture(
        cmd,
        TreeScope::ProcessTree,
        Some(std::time::Duration::from_secs(8)),
    )
    .map_err(|err| format!("run Gen1 boot: {err}"))?;
    match run.kind {
        ExitKind::Success => Ok(0),
        ExitKind::Failure(code) => Ok(code),
        other => Err(format!("Gen1 boot: unexpected exit kind {other:?}")),
    }
}

#[cfg(test)]
mod preparation_cache_policy_tests {
    use super::*;

    fn temp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "aac-gen1-prep-policy-{}-{tag}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn options(cache: Option<PathBuf>, cold: bool, env: Option<PathBuf>) -> PrepareOptions {
        PrepareOptions {
            output_dir: PathBuf::from("/tmp/unused-output"),
            cache_dir: cache,
            cold,
            incremental_env: env,
        }
    }

    #[test]
    fn preparation_cache_policy_rejects_conflicting_incremental_root() {
        let root = temp_root("conflict");
        let cache = root.join("cache");
        let other = root.join("other-incr");
        std::fs::create_dir_all(&other).unwrap();
        let mut notes = Vec::new();
        let err = resolve_incremental_policy(
            &options(Some(cache.clone()), false, Some(other)),
            "rustc",
            "target",
            &[],
            "tree",
            &mut notes,
        )
        .unwrap_err();
        assert!(err.contains("conflicting incremental directories"), "{err}");
        let mut notes = Vec::new();
        let err = resolve_incremental_policy(
            &options(Some(cache.clone()), false, Some(PathBuf::from("rel"))),
            "rustc",
            "target",
            &[],
            "tree",
            &mut notes,
        )
        .unwrap_err();
        assert!(err.contains("not absolute"), "{err}");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn preparation_cache_policy_accepts_same_root_and_isolates_or_disables() {
        let root = temp_root("accept");
        let cache = root.join("cache");
        let incr = cache.join("incr");
        std::fs::create_dir_all(&incr).unwrap();
        let mut notes = Vec::new();
        let policy = resolve_incremental_policy(
            &options(Some(cache.clone()), false, Some(incr.clone())),
            "rustc",
            "target",
            &["--edition".into(), "2021".into()],
            "tree",
            &mut notes,
        )
        .unwrap();
        match &policy {
            preparation_cache::IncrementalPolicy::CacheIsolated {
                root,
                isolation_key,
            } => {
                assert_eq!(root, &incr);
                assert_eq!(
                    isolation_key,
                    &preparation_cache::incremental_key(
                        "rustc",
                        "target",
                        &["--edition".into(), "2021".into()],
                        "tree"
                    )
                );
            }
            other => panic!("unexpected policy {other:?}"),
        }
        let effective = policy.effective_dir().unwrap();
        assert!(effective.starts_with(&incr));
        assert!(notes.iter().any(|n| n.contains("accepted")));

        // A forced cold round disables the shared incremental directory.
        let mut notes = Vec::new();
        let cold = resolve_incremental_policy(
            &options(Some(cache.clone()), true, Some(incr.clone())),
            "rustc",
            "target",
            &[],
            "tree",
            &mut notes,
        )
        .unwrap();
        assert!(matches!(cold, preparation_cache::IncrementalPolicy::Disabled));
        assert!(cold.effective_dir().is_none());
        assert!(notes.iter().any(|n| n.contains("forced cold")));

        // Legacy env keeps direct behavior, non-absolute is ignored, cold disables.
        let direct = root.join("legacy-incr");
        let mut notes = Vec::new();
        let legacy = resolve_incremental_policy(
            &options(None, false, Some(direct.clone())),
            "rustc",
            "target",
            &[],
            "tree",
            &mut notes,
        )
        .unwrap();
        assert!(matches!(legacy, preparation_cache::IncrementalPolicy::LegacyDirect(_)));
        assert_eq!(legacy.effective_dir(), Some(direct.clone()));

        let mut notes = Vec::new();
        let ignored = resolve_incremental_policy(
            &options(None, false, Some(PathBuf::from("rel-incr"))),
            "rustc",
            "target",
            &[],
            "tree",
            &mut notes,
        )
        .unwrap();
        assert!(matches!(ignored, preparation_cache::IncrementalPolicy::Disabled));
        assert!(notes.iter().any(|n| n.contains("ignored")));

        let mut notes = Vec::new();
        let cold_legacy = resolve_incremental_policy(
            &options(None, true, Some(direct)),
            "rustc",
            "target",
            &[],
            "tree",
            &mut notes,
        )
        .unwrap();
        assert!(matches!(cold_legacy, preparation_cache::IncrementalPolicy::Disabled));
        let _ = std::fs::remove_dir_all(root);
    }
}
