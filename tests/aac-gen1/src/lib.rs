#![recursion_limit = "256"]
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

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Mutex, OnceLock};

use ace_source_query::modules::packages::PackageProduct;
use auto_tool_execution::{run_command_capture, ExitKind, TreeScope};

mod boot_oracle;
pub use boot_oracle::expected_boot_reduction;
pub mod certification;
pub mod direct_ac;
pub mod elf;
pub mod mode_diff;
pub mod native_identity;
pub mod pe;
pub mod preparation_cache;
pub mod scalar_trap;

#[cfg(test)]
#[path = "../support/pe_fixture.rs"]
mod pe_fixture;

/// D4 prepares the Auto compile entry only. The PE boot image belongs to MSVC.
pub const SPARK: bool = cfg!(all(
    target_os = "linux",
    target_arch = "aarch64",
    target_env = "gnu"
));
pub const WINDOWS_MSVC: bool = cfg!(all(
    target_os = "windows",
    target_arch = "x86_64",
    target_env = "msvc"
));
/// The compiler, worker and bridge are host tools, distinct from the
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
pub const RECEIPT_FILE: &str = preparation_cache::RECEIPT_FILE;
pub const SPARK_TARGET_TRIPLE: &str = "aarch64-unknown-linux-gnu";
pub const HOST_TARGET_TRIPLE: &str = if WINDOWS_MSVC {
    ace_native::config::MN_TARGET
} else {
    SPARK_TARGET_TRIPLE
};
pub const DEBUG_ABI: &str = if WINDOWS_MSVC {
    ace_native::config::MN_ABI
} else {
    "aapcs64/priv-i32-bool-v1"
};
pub const RELEASE_ABI: &str = if WINDOWS_MSVC {
    HOST_TARGET_TRIPLE
} else {
    "aapcs64-linux-gnu"
};

/// PE generation uses the same linker and reserve for every preparation.
pub const WINDOWS_RUSTC_FLAGS: &[&str] = &[
    "-C",
    "linker=rust-lld.exe",
    "-C",
    "link-arg=/STACK:33554432",
    "-C",
    "link-arg=/timestamp:0",
];
pub const EXPECTED_MODE_ENV: &str = "ACE_GEN1_MODE";
/// Fixed optimization level for the `release` lane (selected by PLAN-1449
/// T-04 measurement and recorded in `docs/guides/gen1-build-modes.md`).
pub const RELEASE_OPT_LEVEL: &str = "3";

/// The two public Gen1 build modes. `debug` uses direct AC + Cranelift;
/// `release` currently borrows A2R + rustc/LLVM at a fixed opt level.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Gen1Mode {
    Debug,
    Release,
}

impl Gen1Mode {
    pub fn parse(value: &str) -> Result<Self, String> {
        match value {
            preparation_cache::MODE_DEBUG => Ok(Gen1Mode::Debug),
            preparation_cache::MODE_RELEASE => Ok(Gen1Mode::Release),
            other => Err(format!(
                "unknown Gen1 build mode `{other}` (only `debug` and `release` are public modes)"
            )),
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Gen1Mode::Debug => preparation_cache::MODE_DEBUG,
            Gen1Mode::Release => preparation_cache::MODE_RELEASE,
        }
    }
    pub fn compile_path(self) -> &'static str {
        match self {
            Gen1Mode::Debug => preparation_cache::COMPILE_PATH_DIRECT_AC,
            Gen1Mode::Release => preparation_cache::COMPILE_PATH_A2R,
        }
    }
    pub fn codegen_backend(self) -> &'static str {
        match self {
            Gen1Mode::Debug => preparation_cache::CODEGEN_BACKEND_CRANELIFT,
            Gen1Mode::Release => preparation_cache::CODEGEN_BACKEND_RUSTC_LLVM,
        }
    }
    pub fn backend(self) -> &'static str {
        match self {
            Gen1Mode::Debug => preparation_cache::BACKEND_DIRECT_AC,
            Gen1Mode::Release => preparation_cache::BACKEND_A2R,
        }
    }
    pub fn abi(self) -> &'static str {
        match self {
            Gen1Mode::Debug => DEBUG_ABI,
            Gen1Mode::Release => RELEASE_ABI,
        }
    }
    pub fn purpose(self) -> &'static str {
        preparation_cache::PURPOSE_GEN1_COMPILE_ENTRY
    }
}

/// Optional expected mode supplied by a consumer through `ACE_GEN1_MODE`.
pub fn expected_mode_from_env() -> Result<Option<Gen1Mode>, String> {
    match std::env::var(EXPECTED_MODE_ENV) {
        Ok(raw) => Gen1Mode::parse(raw.trim()).map(Some),
        Err(std::env::VarError::NotPresent) => Ok(None),
        Err(std::env::VarError::NotUnicode(_)) => Err(format!(
            "{EXPECTED_MODE_ENV} must be valid UTF-8 (`debug` or `release`)"
        )),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrepareCli {
    pub output_dir: PathBuf,
    pub cache_dir: Option<PathBuf>,
    pub cold: bool,
    pub mode: Option<Gen1Mode>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PrepareCliAction {
    Help,
    Run(PrepareCli),
}

pub fn parse_prepare_cli<I>(args: I) -> Result<PrepareCliAction, String>
where
    I: IntoIterator<Item = OsString>,
{
    let mut args = args.into_iter().peekable();
    let mut cache_dir: Option<PathBuf> = None;
    let mut cold = false;
    let mut mode: Option<Gen1Mode> = None;
    let mut mode_seen = false;
    let mut output: Option<PathBuf> = None;
    while let Some(arg) = args.next() {
        let text = arg.to_string_lossy().into_owned();
        match text.as_str() {
            "--cache-dir" => {
                if cache_dir.is_some() {
                    return Err("--cache-dir may only be given once".into());
                }
                let value = args.next().ok_or("--cache-dir requires an absolute path")?;
                let path = PathBuf::from(value);
                if !path.is_absolute() {
                    return Err("--cache-dir requires an absolute path".into());
                }
                cache_dir = Some(path);
            }
            "--cold" => {
                if cold {
                    return Err("--cold may only be given once".into());
                }
                cold = true;
            }
            "--mode" => {
                if mode_seen {
                    return Err(
                        "conflicting --mode arguments: --mode may only be given once".into(),
                    );
                }
                let value = args.next().ok_or("--mode requires `debug` or `release`")?;
                let text = value.to_string_lossy();
                mode = Some(Gen1Mode::parse(text.trim())?);
                mode_seen = true;
            }
            "-h" | "--help" => return Ok(PrepareCliAction::Help),
            other if other.starts_with('-') => {
                return Err(format!("unknown prepare-gen1 option `{other}`").into());
            }
            _ => {
                if output.is_some() {
                    return Err("expected exactly one new absolute preparation directory".into());
                }
                output = Some(PathBuf::from(arg));
            }
        }
    }
    let root = output.ok_or("pass a new absolute preparation directory")?;
    if !root.is_absolute() {
        return Err("expected a new absolute preparation directory".into());
    }
    Ok(PrepareCliAction::Run(PrepareCli {
        output_dir: root,
        cache_dir,
        cold,
        mode,
    }))
}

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

/// PLAN-1508: The five handwritten syntax files retained on disk strictly for
/// RACE until M8.5-E and strictly forbidden from entering `gen1_modules()` or
/// `gen1_compile_modules()`.
pub const HANDWRITTEN_SYNTAX_FILES: [&str; 5] = [
    "syntax_program.at",
    "syntax_lexer.at",
    "syntax_parse.at",
    "syntax_grammar_data.at",
    "syntax_frontend.at",
];

/// Count how many of the five retired handwritten syntax files appear in a
/// module closure (matching either `name.at` or bare stem `name`).
pub fn handwritten_syntax_file_count(modules: &[(String, String)]) -> usize {
    modules
        .iter()
        .filter(|(name, _)| {
            let file = name.rsplit('/').next().unwrap_or(name.as_str());
            let with_ext = if file.ends_with(".at") {
                file.to_owned()
            } else {
                format!("{file}.at")
            };
            HANDWRITTEN_SYNTAX_FILES.contains(&with_ext.as_str())
        })
        .count()
}

/// Fail-closed gate verifying a full-subject Gen1 module closure uses the
/// generated 5-module frontend (`generated-auto-av`) with zero handwritten
/// syntax files and zero handwritten syntax imports.
pub fn verify_generated_frontend_closure(modules: &[(String, String)]) -> Result<(), String> {
    ace_aac_syntax_conformance::m4_profiles::assert_strict_handwritten_isolation(modules)?;
    let hw = handwritten_syntax_file_count(modules);
    if hw != 0 {
        return Err(format!(
            "ERR_HANDWRITTEN_ISOLATION: {hw} handwritten syntax file(s) found in Gen1 closure"
        ));
    }
    let sf = modules
        .iter()
        .find(|(name, _)| name == "semantic_frontend.at")
        .map(|(_, src)| src.as_str())
        .ok_or("ERR_HANDWRITTEN_ISOLATION: missing semantic_frontend.at in Gen1 closure")?;
    if !sf.contains(preparation_cache::FRONTEND_MODE_GENERATED) {
        return Err(format!(
            "ERR_HANDWRITTEN_ISOLATION: semantic_frontend.at does not declare `{}`",
            preparation_cache::FRONTEND_MODE_GENERATED
        ));
    }
    Ok(())
}

/// The whole subject tree S: (module stem, source bytes). `main.at` is
/// appended per build; `hir_schema_data` is synthesized below.
///
/// PLAN-1508: Built directly on top of the generated 5-module frontend
/// (`ace_aac_syntax_conformance::semantic_modules()`, `generated-auto-av`)
/// with ZERO handwritten syntax machine files (`syntax_{program,lexer,parse,
/// grammar_data,frontend}.at` remain untouched on disk for RACE until M8.5-E).
pub fn gen1_modules() -> Vec<(String, String)> {
    let mut files: Vec<(String, String)> = ace_aac_syntax_conformance::semantic_modules();
    files.extend([
        (
            "syntax_snapshot.at".into(),
            include_str!("../../../aac/syntax/syntax_snapshot.at").into(),
        ),
        (
            "client.at".into(),
            include_str!("../../../aac/host/bridge/client.at").into(),
        ),
        (
            "ct_domains_win.at".into(),
            include_str!("../../../aac/host/cte-entry/ct_domains_win.at").into(),
        ),
        (
            "ct_domains_lnx.at".into(),
            include_str!("../../../aac/host/cte-entry/ct_domains_lnx.at").into(),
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
            "codec.at".into(),
            include_str!("../../../aac/support/codec.at").into(),
        ),
        // stem disambiguation, see module header: same bytes, unique path.
        (
            "support_driver.at".into(),
            include_str!("../../../aac/support/driver.at").into(),
        ),
        // crate-local boot reduction helpers (not part of S).
        ("boot_lib.at".into(), include_str!("../boot_lib.at").into()),
    ]);
    files.sort_by(|a, b| a.0.cmp(&b.0));
    verify_generated_frontend_closure(&files)
        .expect("PLAN-1508 strict generated-frontend isolation on gen1_modules()");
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

/// PLAN-1508 (M8 A2): Gen1 compiler-entry module closure paired with
/// [`gen1_modules`] on the generated 5-module frontend (`generated-auto-av`,
/// zero handwritten syntax files).
pub fn gen1_compile_modules() -> Vec<(String, String)> {
    let files = ace_aac_syntax_conformance::semantic_modules();
    verify_generated_frontend_closure(&files)
        .expect("PLAN-1508 strict generated-frontend isolation on gen1_compile_modules()");
    files
}

pub fn compile_fingerprint() -> blake3::Hash {
    fingerprint_of(COMPILE_DRIVER_SOURCE, gen1_compile_modules())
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
    use ace_source_query::modules::packages::{
        assemble_stdlib_sys_inputs, assembled_aggregates_caps,
        compile_package_product_auto_prepared_with_context,
    };

    let mut files = gen1_compile_modules();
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
    let lane_caps = assembled_aggregates_caps();
    compile_package_product_auto_prepared_with_context(
        &inputs,
        "app::main",
        &lane_caps,
        ace_aac_syntax_conformance::BUDGET,
        Some(&ctx),
        |_| Ok(()),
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
    use ace_core::source::packages::{
        AssemblyBackend, PackageAssemblyContext, ProviderChoice, TargetOs,
    };
    use ace_source_query::modules::packages::{
        assemble_stdlib_sys_inputs, assembled_aggregates_caps,
        compile_package_product_auto_prepared_with_context,
    };

    let target = if SPARK {
        TargetOs::Linux
    } else {
        TargetOs::Windows
    };
    let mut ctx = PackageAssemblyContext::new(AssemblyBackend::Ac, ProviderChoice::Auto, target);
    let inputs = assemble_stdlib_sys_inputs(&files, "app::main", &mut ctx)
        .map_err(|e| format!("{tag} assemble sys: {e}"))?;
    let lane_caps = assembled_aggregates_caps();
    compile_package_product_auto_prepared_with_context(
        &inputs,
        "app::main",
        &lane_caps,
        ace_aac_syntax_conformance::BUDGET,
        Some(&ctx),
        |_| Ok(()),
    )
    .map_err(|ds| {
        format!(
            "{tag} compile sys: {} {} {} @{}..{}",
            ds[0].module,
            ds[0].diagnostic.code,
            ds[0].diagnostic.message,
            ds[0].diagnostic.span.start,
            ds[0].diagnostic.span.end
        )
    })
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
            "windows-x64/gen1/stack-33554432/v2"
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
    pub mode: Option<Gen1Mode>,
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
        if WINDOWS_MSVC && candidate.extension().is_none() {
            let exe = candidate.with_extension("exe");
            if exe.is_file() {
                return Ok(exe);
            }
        }
    }
    Err(format!("executable `{name}` was not found on PATH"))
}

fn blake3_file_hex(path: &Path) -> Result<String, String> {
    let bytes = std::fs::read(path).map_err(|err| format!("read {}: {err}", path.display()))?;
    Ok(blake3::hash(&bytes).to_hex().to_string())
}

#[derive(Debug)]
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
    let (linker_name, linker_path, link_args): (&str, PathBuf, &[&str]) = if WINDOWS_MSVC {
        if host_triple != HOST_TARGET_TRIPLE {
            return Err(format!(
                "wrong rustc host {host_triple}: expected {HOST_TARGET_TRIPLE}"
            ));
        }
        let root = Command::new(&rustc_path)
            .args(["--print", "sysroot"])
            .output()
            .map_err(|e| format!("resolve rustc sysroot: {e}"))?;
        if !root.status.success() {
            return Err(format!("rustc --print sysroot failed: {}", root.status));
        }
        let root = String::from_utf8(root.stdout).map_err(|e| e.to_string())?;
        let linker = Path::new(root.trim())
            .join("lib/rustlib")
            .join(&host_triple)
            .join("bin/rust-lld.exe");
        ("rust-lld.exe", linker, &["-flavor", "link", "--version"])
    } else {
        ("cc", resolve_executable("cc")?, &["--version"])
    };
    let started = std::time::Instant::now();
    let link_version = Command::new(&linker_path)
        .args(link_args)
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
        "args": link_args,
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
    let rustc_digest = rustc_digest.map_err(|_| "rustc digest thread panicked".to_owned())??;
    let linker_digest = linker_digest.map_err(|_| "linker digest thread panicked".to_owned())??;
    let preparer_digest =
        preparer_digest.map_err(|_| "preparer digest thread panicked".to_owned())??;
    let linker_version_line = version_text.replace(['\r', '\n'], " ");
    let linker_identity = format!(
        "{linker_name}|{}|{linker_digest}",
        linker_version_line.trim()
    );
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
                Ok(preparation_cache::IncrementalPolicy::LegacyDirect(
                    dir.clone(),
                ))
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

#[derive(Debug)]
struct DirectToolProbe {
    host_triple: String,
    linker_path: PathBuf,
    linker_identity: String,
    preparer_path: PathBuf,
    preparer_digest: String,
    children: Vec<serde_json::Value>,
}

/// Probe the actual host tools used by the `debug` direct AC lane: the
/// explicit LLD path (the generation stage never runs rustc or A2R) and the
/// preparer executable identity. Missing/non-absolute/unreadable linker is a
/// named refusal before any build work begins.
fn probe_direct_linker() -> Result<DirectToolProbe, String> {
    let raw = std::env::var_os("ACE_LINUX_ELF_LINKER").ok_or_else(|| {
        "PREPARATION_REQUIRED: ACE_LINUX_ELF_LINKER is unset (debug direct AC requires the absolute LLD path)"
            .to_owned()
    })?;
    let linker_path = PathBuf::from(&raw);
    if !linker_path.is_absolute() || !linker_path.is_file() {
        return Err(format!(
            "missing or nonabsolute ELF linker: {}",
            linker_path.display()
        ));
    }
    let started = std::time::Instant::now();
    let version = Command::new(&linker_path)
        .arg("--version")
        .output()
        .map_err(|err| format!("run ELF linker identity probe: {err}"))?;
    if !version.status.success() {
        return Err(format!("read ELF linker identity: {}", version.status));
    }
    let mut version_text = String::from_utf8_lossy(&version.stdout).trim().to_owned();
    if version_text.is_empty() {
        version_text = String::from_utf8_lossy(&version.stderr).trim().to_owned();
    }
    let linker_digest = blake3_file_hex(&linker_path)?;
    let preparer_path =
        std::env::current_exe().map_err(|err| format!("locate preparer executable: {err}"))?;
    let preparer_digest = blake3_file_hex(&preparer_path)?;
    let version_line = version_text.replace(['\r', '\n'], " ");
    Ok(DirectToolProbe {
        host_triple: SPARK_TARGET_TRIPLE.to_owned(),
        linker_identity: format!("ld.lld|{}|{linker_digest}", version_line.trim()),
        linker_path: linker_path.clone(),
        preparer_path,
        preparer_digest,
        children: vec![serde_json::json!({
            "stage": "identity-probe",
            "program": linker_path.display().to_string(),
            "args": ["--version"],
            "status": "success",
            "duration_ms": started.elapsed().as_millis() as u64,
        })],
    })
}

fn probe_windows_linker() -> Result<DirectToolProbe, String> {
    let (lld, sdk, kernel32) = ace_native::link_driver::collections_link_identities()
        .map_err(|e| format!("resolve Windows linker: {e:?}"))?;
    let linker_path = std::env::var_os("AC741_RUST_LLD")
        .map(PathBuf::from)
        .filter(|path| path.is_file())
        .map(Ok)
        .unwrap_or_else(|| ace_core::link::find_rust_lld().map_err(|e| e.message))?;
    let preparer_path = std::env::current_exe().map_err(|e| e.to_string())?;
    Ok(DirectToolProbe {
        host_triple: HOST_TARGET_TRIPLE.to_owned(),
        linker_path,
        linker_identity: format!("rust-lld|{lld}|{sdk}|{kernel32}"),
        preparer_digest: blake3_file_hex(&preparer_path)?,
        preparer_path,
        children: Vec::new(),
    })
}

fn resolve_tool_source(
    env_name: &str,
    exe_name: &str,
    missing_hint: &str,
    preparer_dir: Option<&Path>,
) -> Result<PathBuf, String> {
    std::env::var_os(env_name)
        .map(PathBuf::from)
        .filter(|p| p.is_absolute() && p.is_file())
        .or_else(|| {
            preparer_dir
                .map(|d| d.join(exe_name))
                .filter(|p| p.is_file())
        })
        .ok_or_else(|| missing_hint.to_owned())
}

/// Private experiment producer. Never reached from public prepare-gen1 CLI.
pub fn prepare_experiment(
    options: &PrepareOptions,
    runtime: &Path,
    opt: &str,
    algorithm: &str,
    mismatch: Option<usize>,
) -> Result<(preparation_cache::PrepareReport, String), Box<dyn std::error::Error>> {
    if !SPARK
        || options.mode != Some(Gen1Mode::Debug)
        || std::env::var("ACE_PREPARE_GEN1_COMPILE_ONLY").as_deref() != Ok("1")
        || (mismatch.is_some() && (!options.cold || options.cache_dir.is_some()))
    {
        return Err("experiment requires Spark debug compile-only and isolated cold faults".into());
    }
    let mut config = ace_native::gen1_codegen::Config::new(opt, algorithm)?;
    if let Some(i) = mismatch {
        config = config.with_mismatch_at(i);
    }
    let caps = direct_ac::requested_caps()?;
    let desc = native_identity::descriptor(&config, &caps, true);
    let report = prepare_direct_debug(config, caps, true, options, runtime)?;
    let pin = native_identity::issue_pin(&options.output_dir, &report, &desc)?;
    Ok((report, pin))
}

fn prepare_direct_debug(
    config: ace_native::gen1_codegen::Config,
    caps: Vec<String>,
    experiment: bool,
    options: &PrepareOptions,
    runtime: &Path,
) -> Result<preparation_cache::PrepareReport, Box<dyn std::error::Error>> {
    if !runtime.is_absolute() || !runtime.is_file() {
        return Err(
            "ACE_AAC_COLLECTIONS_LIB must name an absolute existing collections runtime archive"
                .into(),
        );
    }
    let identity_started = std::time::Instant::now();
    let (runtime_identity, probe) = std::thread::scope(|scope| {
        let runtime_handle = scope.spawn(|| ace_native::collections_runtime::file_hash(runtime));
        let probe_result = if WINDOWS_MSVC {
            probe_windows_linker()
        } else {
            probe_direct_linker()
        };
        (runtime_handle.join(), probe_result)
    });
    let runtime_identity =
        runtime_identity.map_err(|_| "runtime identity thread panicked".to_owned())??;
    let probe = probe?;
    let mut notes: Vec<String> = vec![format!(
        "debug mode uses direct AC -> Cranelift (no A2R/rustc); probed linker {}; preparer {}; dedicated tree {}",
        probe.linker_path.display(),
        probe.preparer_path.display(),
        std::fs::canonicalize(env!("CARGO_MANIFEST_DIR"))
            .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
            .display()
    )];
    if let Some(env_dir) = &options.incremental_env {
        notes.push(format!(
            "ACE_PREPARE_GEN1_RUSTC_INCR={} ignored: debug direct AC mode does not use rustc incremental directories",
            env_dir.display()
        ));
    }
    if options.cold {
        notes.push(
            "forced cold debug build: cache hit ignored and direct AC generation re-run".into(),
        );
    }
    let codegen_args: Vec<String> = Vec::new();
    let modules = gen1_compile_modules();
    let stdlib: Vec<(String, String)> = ace_core::source::packages::stdlib_assembled_files()
        .into_iter()
        .chain(ace_core::source::packages::stdlib_sys_files())
        .collect();
    let lockfile = include_str!("../../../Cargo.lock").to_owned();
    let fingerprint = fingerprint_of_ref(COMPILE_DRIVER_SOURCE, &modules)
        .to_hex()
        .to_string();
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
    let _ = tree_identity;
    let incremental = preparation_cache::IncrementalPolicy::Disabled;
    let preparer_dir = probe.preparer_path.parent().map(Path::to_path_buf);
    let bridge_source = resolve_tool_source(
        "ACE_AAC1053_BRIDGE",
        BRIDGE_EXE,
        "set ACE_AAC1053_BRIDGE to the built bridge",
        preparer_dir.as_deref(),
    )?;
    let worker_source = resolve_tool_source(
        "ACE_AAC1053_WORKER",
        WORKER_EXE,
        "build gen1-worker and set ACE_AAC1053_WORKER (or keep it in this target dir)",
        preparer_dir.as_deref(),
    )?;
    let key_inputs = preparation_cache::KeyInputs {
        // ISA experiments and their AArch64-specific proof are Spark-only.
        native_config: SPARK.then(|| native_identity::descriptor(&config, &caps, experiment)),
        purpose: preparation_cache::PURPOSE_GEN1_COMPILE_ENTRY.to_owned(),
        backend: preparation_cache::BACKEND_DIRECT_AC.to_owned(),
        mode: preparation_cache::MODE_DEBUG.to_owned(),
        compile_path: preparation_cache::COMPILE_PATH_DIRECT_AC.to_owned(),
        codegen_backend: preparation_cache::CODEGEN_BACKEND_CRANELIFT.to_owned(),
        target: target.clone(),
        abi: DEBUG_ABI.to_owned(),
        frontend: preparation_cache::FRONTEND_SEMANTIC_DRIVER.to_owned(),
        frontend_mode: preparation_cache::FRONTEND_MODE_GENERATED.to_owned(),
        handwritten_syntax_files: handwritten_syntax_file_count(&modules),
        implementation: preparation_cache::PRODUCT_IMPLEMENTATION_AXIS.to_owned(),
        execution_target: probe.host_triple.clone(),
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
        a2r_schema: "not-used".to_owned(),
        rust_provider: "not-used".to_owned(),
        rust_print_version: "not-used".to_owned(),
        rustc_identity: "not-used".to_owned(),
        rustc_digest: "none".to_owned(),
        rustc_args: codegen_args.clone(),
        linker_identity: probe.linker_identity.clone(),
        runtime_identity: runtime_identity.clone(),
        format_version: preparation_cache::CACHE_FORMAT.to_owned(),
    };
    let identity_ms = identity_started.elapsed().as_millis();
    let tool_identity = format!(
        "direct-ac-cranelift|target={}|abi={}|linker={}",
        probe.host_triple, DEBUG_ABI, probe.linker_identity
    );
    let request = preparation_cache::PrepareRequest {
        output_dir: options.output_dir.clone(),
        cache_root: options.cache_dir.clone(),
        force_cold: options.cold,
        key_inputs,
        fingerprint,
        runtime_identity,
        tool_identity,
        rustc_identity_digest: "none".to_owned(),
        linker_identity: probe.linker_identity.clone(),
        codegen_args,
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
        let work_root = ctx.staging_dir.join(".direct-ac-work");
        if WINDOWS_MSVC {
            let t = std::time::Instant::now();
            let mut files = gen1_compile_modules();
            files.push(("main.at".to_owned(), COMPILE_DRIVER_SOURCE.to_owned()));
            let product = product_from("aac1053-compile", files)?;
            ctx.timings.gen0_check_ms += t.elapsed().as_millis();
            let runtime_identity = ace_native::collections_runtime::file_hash(runtime)
                .map_err(|e| format!("{e:?}"))?;
            let link = std::time::Instant::now();
            let built = ace_native::driver::MnDriver::ephemeral()
                .build_hosted_collections_checked(
                    &product.compiled.checked,
                    "d_main",
                    &work_root,
                    runtime,
                    &runtime_identity,
                    1053,
                )
                .map_err(|e| format!("build Windows Direct AC compiler: {e:?}"))?;
            ctx.timings.rustc_link_ms += link.elapsed().as_millis();
            let bytes = std::fs::read(&built.exe_path).map_err(|e| e.to_string())?;
            pe::verify_declared_runtime_imports(&bytes)?;
            ctx.details.insert(
                "windows_direct_ac".into(),
                serde_json::json!({
                    "target": HOST_TARGET_TRIPLE,
                    "abi": DEBUG_ABI,
                    "pe_blake3": host_tool_digest(&bytes)?.to_hex().to_string(),
                    "rustc_invoked": false, "a2r_invoked": false,
                }),
            );
            return std::fs::write(&ctx.compiler_path, bytes).map_err(|e| e.to_string());
        }
        match direct_ac::build_configured(&work_root, runtime, Ok(caps.clone()), Ok(config.clone()))
        {
            Ok(artifact) => {
                let ms = |name: &str| artifact.stages_ms.get(name).copied().unwrap_or(0) as u128;
                ctx.timings.gen0_check_ms += ms("assemble") + ms("closure_compare") + ms("check");
                ctx.timings.a2r_emit_ms +=
                    ms("lowering") + ms("authorize") + ms("units_admit") + ms("emit");
                ctx.timings.rustc_link_ms += ms("link");
                for (name, duration) in &artifact.stages_ms {
                    ctx.children.push(serde_json::json!({
                        "stage": format!("direct-ac-{name}"),
                        "duration_ms": duration,
                        "status": "success",
                    }));
                }
                ctx.children.push(serde_json::json!({
                    "stage": "direct-ac-build",
                    "program": "in-process",
                    "compile_path": "direct-ac",
                    "codegen_backend": "cranelift",
                    "rustc_invoked": false,
                    "a2r_invoked": false,
                    "status": "success",
                    "duration_ms": artifact.total_ms,
                }));
                ctx.details.insert(
                    "direct_ac".into(),
                    serde_json::json!({
                        "compile_path": "direct-ac",
                        "codegen_backend": "cranelift",
                        "target": artifact.target,
                        "abi": artifact.abi,
                        "arm": artifact.arm,
                        "lang_error": artifact.lang_error,
                        "module_manifest": artifact.module_manifest,
                        "closure_compare": artifact.closure_compare,
                        "authorization": artifact.authorization,
                        "stages_ms": artifact.stages_ms,
                        "stage_trace": artifact.trace_json,
                        "runtime": {
                            "path": artifact.runtime_path,
                            "blake3": artifact.runtime_blake3,
                        },
                        "elf_bytes": artifact.elf_bytes.len(),
                        "elf_blake3": blake3::hash(&artifact.elf_bytes).to_hex().to_string(),
                        "link_arm_digest": artifact.arm_digest,
                        "link_receipt_blake3": artifact.link_receipt.as_ref().map(|b| blake3::hash(b).to_hex().to_string()),
                        "units": artifact.units,
                        "rustc_invoked": false,
                        "a2r_invoked": false,
                    }),
                );
                std::fs::write(&ctx.compiler_path, &artifact.elf_bytes).map_err(|err| {
                    format!(
                        "write direct AC compiler {}: {err}",
                        ctx.compiler_path.display()
                    )
                })?;
                Ok(())
            }
            Err(failure) => Err(format!(
                "direct AC Gen1 generation refused at [{}] {}: {}",
                failure.stage, failure.code, failure.message
            )),
        }
    };
    let report = preparation_cache::prepare_with_cache(&request, build)
        .map_err(|err| format!("compile-only prepare_gen1 (debug) failed: {err}"))?;
    Ok(report)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum A2rLane {
    Release,
    Baseline,
}

fn prepare_a2r_lane(
    options: &PrepareOptions,
    runtime: &Path,
    lane: A2rLane,
) -> Result<preparation_cache::PrepareReport, Box<dyn std::error::Error>> {
    let identity_started = std::time::Instant::now();
    let (runtime_identity, probe) = std::thread::scope(|scope| {
        let runtime_handle = scope.spawn(|| ace_native::collections_runtime::file_hash(runtime));
        let probe_result = probe_build_tools();
        (runtime_handle.join(), probe_result)
    });
    let runtime_identity =
        runtime_identity.map_err(|_| "runtime identity thread panicked".to_owned())??;
    let probe = probe?;
    let mut codegen_args: Vec<String> = match lane {
        A2rLane::Release => vec![
            "--edition".to_owned(),
            "2021".to_owned(),
            "-C".to_owned(),
            format!("opt-level={RELEASE_OPT_LEVEL}"),
            "-C".to_owned(),
            "debug-assertions=yes".to_owned(),
            "-C".to_owned(),
            "overflow-checks=yes".to_owned(),
        ],
        A2rLane::Baseline => vec![
            "--edition".to_owned(),
            "2021".to_owned(),
            "-C".to_owned(),
            "debug-assertions=yes".to_owned(),
            "-C".to_owned(),
            "overflow-checks=yes".to_owned(),
        ],
    };
    if WINDOWS_MSVC {
        codegen_args.extend(WINDOWS_RUSTC_FLAGS.iter().map(|s| s.to_string()));
    }
    let mut notes: Vec<String> = vec![format!(
        "probed rustc {} and linker {}; preparer {}; dedicated tree {}",
        probe.rustc_path.display(),
        probe.linker_path.display(),
        probe.preparer_path.display(),
        std::fs::canonicalize(env!("CARGO_MANIFEST_DIR"))
            .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")))
            .display()
    )];
    let modules = gen1_compile_modules();
    let stdlib: Vec<(String, String)> = ace_core::source::packages::stdlib_assembled_files()
        .into_iter()
        .chain(ace_core::source::packages::stdlib_sys_files())
        .collect();
    let lockfile = include_str!("../../../Cargo.lock").to_owned();
    let fingerprint = fingerprint_of_ref(COMPILE_DRIVER_SOURCE, &modules)
        .to_hex()
        .to_string();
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
    let rustc_key_identity = format!("{}\n{}", probe.rustc_tool_id.trim_end(), probe.rustc_digest);
    let incremental = match lane {
        A2rLane::Release => {
            let policy = resolve_incremental_policy(
                options,
                &rustc_key_identity,
                &target,
                &codegen_args,
                &tree_identity,
                &mut notes,
            )?;
            policy
        }
        A2rLane::Baseline => {
            notes.push(
                "comparison-only baseline: 1406 original A2R parameters, cold build without cache/incremental".into(),
            );
            preparation_cache::IncrementalPolicy::Disabled
        }
    };
    let preparer_dir = probe.preparer_path.parent().map(Path::to_path_buf);
    let bridge_source = resolve_tool_source(
        "ACE_AAC1053_BRIDGE",
        BRIDGE_EXE,
        "set ACE_AAC1053_BRIDGE to the built bridge",
        preparer_dir.as_deref(),
    )?;
    let worker_source = resolve_tool_source(
        "ACE_AAC1053_WORKER",
        WORKER_EXE,
        "build gen1-worker and set ACE_AAC1053_WORKER (or keep it in this target dir)",
        preparer_dir.as_deref(),
    )?;
    let mode_str = match lane {
        A2rLane::Release => preparation_cache::MODE_RELEASE,
        A2rLane::Baseline => preparation_cache::MODE_BASELINE_A2R,
    };
    let purpose = match lane {
        A2rLane::Release => preparation_cache::PURPOSE_GEN1_COMPILE_ENTRY,
        A2rLane::Baseline => preparation_cache::PURPOSE_BASELINE_A2R,
    };
    let key_inputs = preparation_cache::KeyInputs {
        native_config: None,
        purpose: purpose.to_owned(),
        backend: preparation_cache::BACKEND_A2R.to_owned(),
        mode: mode_str.to_owned(),
        compile_path: preparation_cache::COMPILE_PATH_A2R.to_owned(),
        codegen_backend: preparation_cache::CODEGEN_BACKEND_RUSTC_LLVM.to_owned(),
        target: target.clone(),
        abi: RELEASE_ABI.to_owned(),
        frontend: preparation_cache::FRONTEND_SEMANTIC_DRIVER.to_owned(),
        frontend_mode: preparation_cache::FRONTEND_MODE_GENERATED.to_owned(),
        handwritten_syntax_files: handwritten_syntax_file_count(&modules),
        implementation: preparation_cache::PRODUCT_IMPLEMENTATION_AXIS.to_owned(),
        execution_target: probe.host_triple.clone(),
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
    let opt_level = match lane {
        A2rLane::Release => Some(RELEASE_OPT_LEVEL.to_owned()),
        A2rLane::Baseline => None,
    };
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
        codegen_args,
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
        let product = compile_gen1_compile()
            .map_err(|err| format!("compile-only Gen1 compile_gen1_compile failed: {err}"))?;
        ctx.timings.gen0_check_ms += check_started.elapsed().as_millis();
        ctx.children.push(serde_json::json!({
            "stage": "gen0-check",
            "note": "assemble_stdlib_sys_inputs + compile_package_product_auto_prepared_with_context",
            "status": "success",
            "duration_ms": check_started.elapsed().as_millis() as u64,
        }));

        let emit_started = std::time::Instant::now();
        std::fs::create_dir_all(&ctx.generated_dir).map_err(|err| {
            format!(
                "create generated directory {}: {err}",
                ctx.generated_dir.display()
            )
        })?;
        let view = ace_a2x_rust::SemanticView::from_checked(&product.compiled.checked)
            .map_err(|err| format!("emit aac1053-compile view: {err:?}"))?;
        let program = ace_a2x_rust::lower_language_program(&view, "main")
            .map_err(|err| format!("emit aac1053-compile lower: {err:?}"))?;
        let exec_mode = if opt_level.is_some() {
            "release"
        } else {
            "debug"
        };
        let exec_cfg =
            ace_a2x_rust::canonical_execution_config(exec_mode, 67_108_864, None, false, false);
        let fileset = ace_a2x_rust::assemble_language_file_set(
            &view,
            &program,
            &product.compiled.input_hash,
            &product.compiled.input_hash,
            &exec_cfg,
            "main",
        );
        let emitted_count = fileset.files.len();
        for (path, source) in &fileset.files {
            std::fs::write(ctx.generated_dir.join(path), source)
                .map_err(|err| format!("write generated source {}: {err}", path))?;
        }
        ctx.timings.a2r_emit_ms += emit_started.elapsed().as_millis();
        ctx.children.push(serde_json::json!({
            "stage": "a2r-emit",
            "note": "ace_a2x_rust::assemble_language_file_set + generated file write",
            "files": emitted_count,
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
        ctx.details.insert(
            "a2r".into(),
            serde_json::json!({
                "compile_path": "a2r",
                "codegen_backend": "rustc-llvm",
                "opt_level": opt_level,
                "a2r_schema": ace_a2x_store::modules::packages::PKG_A2X_SCHEMA,
                "emitted_files": emitted_count,
                "rustc_program": rustc_path.display().to_string(),
                "rustc_args": ctx.actual_rustc_args,
                "rustc_invoked": true,
                "a2r_invoked": true,
            }),
        );
        Ok(())
    };

    let label = match lane {
        A2rLane::Release => "release",
        A2rLane::Baseline => "baseline-a2r",
    };
    let report = preparation_cache::prepare_with_cache(&request, build)
        .map_err(|err| format!("compile-only prepare_gen1 ({label}) failed: {err}"))?;
    Ok(report)
}

/// Comparison-only PLAN-1449 entry: same source/tools as current tree but the
/// 1406 original A2R codegen parameters. Never a public mode and never used
/// as an automatic fallback; consumers reject its `baseline-a2r` manifest.
pub fn prepare_gen1_baseline_with_options(
    options: &PrepareOptions,
    runtime: &Path,
) -> Result<preparation_cache::PrepareReport, Box<dyn std::error::Error>> {
    if !SPARK {
        return Err("comparison-only A2R baseline is implemented for Spark only".into());
    }
    if options.cache_dir.is_some() || !options.cold {
        return Err("comparison-only A2R baseline requires a cold build without cache".into());
    }
    prepare_a2r_lane(options, runtime, A2rLane::Baseline)
}

/// PLAN-1447 cached entry for the Spark compile-only lane, extended by
/// PLAN-1449 with the two public build modes. Omitting `--mode` on Spark
/// selects `debug` (direct AC -> Cranelift); `release` uses A2R -> rustc/LLVM
/// with the fixed measured optimization level.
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
    if !SPARK && !WINDOWS_MSVC {
        if options.cache_dir.is_some() || options.cold || options.mode.is_some() {
            return Err(
                "explicit preparation cache, forced cold build and build modes are implemented for the Spark compile-only lane"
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
    // Preserve the historical Windows A2R route, now with public release
    // arguments and a full v3 preparation. Never fall back between modes.
    let mode = options.mode.unwrap_or(if WINDOWS_MSVC {
        Gen1Mode::Release
    } else {
        Gen1Mode::Debug
    });
    let report = match mode {
        Gen1Mode::Debug => prepare_direct_debug(
            ace_native::gen1_codegen::Config::new("none", "backtracking")?,
            direct_ac::requested_caps()?,
            false,
            options,
            runtime,
        )?,
        Gen1Mode::Release => prepare_a2r_lane(options, runtime, A2rLane::Release)?,
    };
    let with_boot = std::env::var("ACE_PREPARE_GEN1_WITH_BOOT")
        .map(|v| v == "1" || v.eq_ignore_ascii_case("true"))
        .unwrap_or(false);
    if WINDOWS_MSVC {
        scalar_trap::prepare(&options.output_dir)?;
        if !compile_only || with_boot {
            prepare_windows_gen1_boot(&options.output_dir, runtime)?;
        }
    } else if with_boot {
        prepare_spark_gen1_boot(&options.output_dir, runtime)?;
    }
    Ok(report)
}

/// PLAN-1497: build the Spark Linux ARM64 static ELF64 Gen1 boot executable
/// (`aac1053-gen1.exe`) and `driver.manifest` from the whole subject tree `S`
/// (`gen1_modules()` + `GEN1_MAIN_SOURCE`) using the Gen0 Rust AC frontend,
/// Cranelift AArch64 backend, and `ld.lld -static --build-id=none`.
pub fn prepare_spark_gen1_boot(
    root: &Path,
    runtime: &Path,
) -> Result<PathBuf, Box<dyn std::error::Error>> {
    if !SPARK {
        return Err("prepare_spark_gen1_boot is only supported on Spark Linux ARM64".into());
    }
    let runtime_identity = ace_native::collections_runtime::file_hash(runtime)?;
    let product = compile_gen1().map_err(|e| format!("compile whole AAC subject S: {e}"))?;
    let caps = direct_ac::requested_caps()?;
    let workdir = root.join(".spark-gen1-boot-work");
    let _ = std::fs::remove_dir_all(&workdir);
    let exe = root.join(GEN1_EXE);
    let built = ace_native::linux_lang::build_stdlib_ac_linux_for_target_wide_exit(
        ace_native::mn_target::TargetDesc::LINUX_AARCH64,
        &product.compiled.checked,
        "main",
        &caps,
        &workdir,
        &exe,
        runtime,
        1053,
        boot_wide_exit_nonce(),
    );
    let _ = std::fs::remove_dir_all(&workdir);
    match built {
        ace_native::linux_lang::LinuxAcBuildOutcome::Ready { .. } => {}
        other => {
            return Err(format!("build Spark Gen1 boot ELF failed: {other:?}").into());
        }
    }
    let bytes = std::fs::read(&exe)?;
    elf::verify_declared_elf_runtime(&bytes)
        .map_err(|e| format!("Spark Gen1 boot ELF audit failed: {e}"))?;
    let observed = run_gen1_boot(&exe)?;
    let expected = expected_boot_reduction();
    if observed != expected {
        let _ = std::fs::remove_file(&exe);
        return Err(format!(
            "Spark Gen1 boot exit {observed} differs from independent reference {expected}"
        )
        .into());
    }
    let digest = blake3::hash(&bytes);
    let manifest = format!(
        "{}\n{}\n{}\nspark-gen0-ac-boot|target={}\n",
        gen1_fingerprint(),
        digest,
        runtime_identity,
        SPARK_TARGET_TRIPLE,
    );
    std::fs::write(root.join(DRIVER_MANIFEST), manifest)?;
    Ok(exe)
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
        mode: None,
    };
    let report = prepare_gen1_with_options(&options, runtime)?;
    if WINDOWS_MSVC && root.join(GEN1_EXE).is_file() {
        return Ok(root.join(GEN1_EXE));
    }
    Ok(report.exe)
}

fn prepare_windows_gen1_boot(
    root: &Path,
    runtime: &Path,
) -> Result<(), Box<dyn std::error::Error>> {
    let runtime_identity = ace_native::collections_runtime::file_hash(runtime)?;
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
    let image = std::fs::read(&built.exe_path)?;
    pe::verify_declared_runtime_imports(&image)?;
    let digest = host_tool_digest(&image)?;
    std::fs::write(root.join(GEN1_EXE), &image)?;
    let manifest = format!(
        "{}\n{digest}\n{runtime_identity}\nwindows-gen0-ac-boot|target={HOST_TARGET_TRIPLE}\n",
        gen1_fingerprint()
    );
    std::fs::write(root.join(DRIVER_MANIFEST), manifest)?;
    Ok(())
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
            let view = ace_a2x_rust::SemanticView::from_checked(&compile.compiled.checked)
                .map_err(|e| format!("emit aac1053-compile view: {e:?}"))?;
            let program = ace_a2x_rust::lower_language_program(&view, "main")
                .map_err(|e| format!("emit aac1053-compile lower: {e:?}"))?;
            let exec_cfg =
                ace_a2x_rust::canonical_execution_config("release", 67_108_864, None, false, false);
            let fileset = ace_a2x_rust::assemble_language_file_set(
                &view,
                &program,
                &compile.compiled.input_hash,
                &compile.compiled.input_hash,
                &exec_cfg,
                "main",
            );
            for (path, source) in &fileset.files {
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

fn admit_preparation(
    root: &Path,
    expected: Option<Gen1Mode>,
) -> Result<(PathBuf, preparation_cache::CompileManifest), String> {
    admit_bound(root, expected, None)
}

pub fn admit_consumer(
    root: &Path,
    expected: Option<Gen1Mode>,
) -> Result<(PathBuf, preparation_cache::CompileManifest), String> {
    admit_bound(root, expected, native_identity::consumer_pin()?.as_deref())
}

fn admit_bound(
    root: &Path,
    expected_mode: Option<Gen1Mode>,
    pin: Option<&str>,
) -> Result<(PathBuf, preparation_cache::CompileManifest), String> {
    if !root.is_absolute() {
        return Err("preparation directory must be absolute".into());
    }
    let text = std::fs::read_to_string(root.join(COMPILE_MANIFEST))
        .map_err(|err| format!("read Gen1 manifest: {err}"))?;
    let parsed = preparation_cache::parse_compile_manifest(&text)
        .map_err(|err| format!("Gen1 manifest: {err}"))?;
    if let Some(expected) = pin {
        native_identity::verify_pin(root, &parsed, expected)?;
    } else if parsed.format.as_deref() != Some(preparation_cache::COMPILE_MANIFEST_FORMAT) {
        return Err(format!(
            "unsupported Gen1 manifest format `{}`; old manifests cannot stand in for a public mode",
            parsed.format.as_deref().unwrap_or("<missing>")
        ));
    }
    let mode_text = parsed
        .mode
        .as_deref()
        .ok_or("Gen1 manifest is missing mode")?;
    let mode = Gen1Mode::parse(mode_text)
        .map_err(|err| format!("Gen1 manifest declares a non-public mode: {err}"))?;
    if let Some(expected) = expected_mode {
        if mode != expected {
            return Err(format!(
                "Gen1 preparation mode `{}` does not match expected `{}`",
                mode.as_str(),
                expected.as_str()
            ));
        }
    }
    let expected = mode;
    for (field, actual, wanted) in [
        (
            "purpose",
            parsed.purpose.as_deref(),
            Some(expected.purpose()),
        ),
        (
            "backend",
            parsed.backend.as_deref(),
            Some(expected.backend()),
        ),
        (
            "compile_path",
            parsed.compile_path.as_deref(),
            Some(expected.compile_path()),
        ),
        (
            "codegen_backend",
            parsed.codegen_backend.as_deref(),
            Some(expected.codegen_backend()),
        ),
        ("abi", parsed.abi.as_deref(), Some(expected.abi())),
        (
            "frontend",
            parsed.frontend.as_deref(),
            Some(preparation_cache::FRONTEND_SEMANTIC_DRIVER),
        ),
        (
            "frontend_mode",
            parsed.frontend_mode.as_deref(),
            Some(preparation_cache::FRONTEND_MODE_GENERATED),
        ),
        (
            "implementation",
            parsed.implementation.as_deref(),
            Some(preparation_cache::PRODUCT_IMPLEMENTATION_AXIS),
        ),
    ] {
        if actual != wanted {
            return Err(format!(
                "Gen1 manifest {field} `{}` does not match {} mode `{}`",
                actual.unwrap_or("<missing>"),
                expected.as_str(),
                wanted.unwrap_or("<unknown>")
            ));
        }
    }
    if parsed.handwritten_syntax_files != Some(0) {
        return Err(format!(
            "Gen1 manifest handwritten_syntax_files `{:?}` must be 0 (generated-auto-av isolation)",
            parsed.handwritten_syntax_files
        ));
    }
    let target = parsed
        .target
        .as_deref()
        .ok_or("Gen1 manifest is missing target")?;
    if target != HOST_TARGET_TRIPLE {
        return Err(format!(
            "Gen1 manifest target `{target}` is not the host target `{HOST_TARGET_TRIPLE}`"
        ));
    }
    if parsed.execution_target.as_deref() != Some(target) {
        return Err("Gen1 manifest execution_target does not match target".into());
    }
    if parsed.key.as_deref().map(str::is_empty).unwrap_or(true) {
        return Err("Gen1 manifest is missing the preparation key".into());
    }
    let fingerprint = compile_fingerprint().to_hex().to_string();
    if parsed.fingerprint != fingerprint {
        return Err("Gen1 preparation is stale (source fingerprint differs)".into());
    }
    let exe = root.join(COMPILE_EXE);
    let bytes = std::fs::read(&exe).map_err(|err| format!("read Gen1 executable: {err}"))?;
    let digest = host_tool_digest(&bytes)?.to_hex().to_string();
    if parsed.digest != digest {
        return Err("Gen1 executable digest differs from preparation".into());
    }
    // Cross-check the accompanying preparation receipt and tool manifest so a
    // single-field edit cannot masquerade as another mode/combination.
    let receipt_text = std::fs::read_to_string(root.join(preparation_cache::RECEIPT_FILE))
        .map_err(|err| format!("read Gen1 preparation receipt: {err}"))?;
    let receipt: serde_json::Value = serde_json::from_str(&receipt_text)
        .map_err(|err| format!("parse Gen1 preparation receipt: {err}"))?;
    for (field, wanted) in [
        ("schema", "aac-gen1-preparation/1".to_owned()),
        ("format", preparation_cache::CACHE_FORMAT.to_owned()),
        ("key", parsed.key.clone().unwrap_or_default()),
        ("mode", expected.as_str().to_owned()),
        ("backend", expected.backend().to_owned()),
        ("purpose", expected.purpose().to_owned()),
        ("compile_path", expected.compile_path().to_owned()),
        ("codegen_backend", expected.codegen_backend().to_owned()),
        ("target", target.to_owned()),
        ("abi", expected.abi().to_owned()),
        (
            "frontend",
            preparation_cache::FRONTEND_SEMANTIC_DRIVER.to_owned(),
        ),
        (
            "frontend_mode",
            preparation_cache::FRONTEND_MODE_GENERATED.to_owned(),
        ),
        (
            "implementation",
            preparation_cache::PRODUCT_IMPLEMENTATION_AXIS.to_owned(),
        ),
        ("execution_target", target.to_owned()),
        ("cache_scope", "gen1-compile-entry".to_owned()),
        ("fingerprint", parsed.fingerprint.clone()),
        ("compiler_digest", parsed.digest.clone()),
        ("runtime_identity", parsed.runtime_identity.clone()),
        ("tool_identity", parsed.tool_identity.trim_end().to_owned()),
        (
            "linker_identity",
            parsed.linker_identity.clone().unwrap_or_default(),
        ),
        (
            "rustc_identity_digest",
            parsed.rustc_identity_digest.clone().unwrap_or_default(),
        ),
    ] {
        let receipt_value = receipt.get(field).and_then(|v| v.as_str());
        let matches = if field == "tool_identity" {
            receipt_value.map(str::trim_end) == Some(wanted.as_str())
        } else {
            receipt_value == Some(wanted.as_str())
        };
        if !matches {
            return Err(format!(
                "Gen1 preparation receipt {field} does not match compile.manifest"
            ));
        }
    }
    if receipt
        .get("handwritten_syntax_files")
        .and_then(|v| v.as_u64())
        != Some(0)
    {
        return Err(
            "Gen1 preparation receipt handwritten_syntax_files does not match compile.manifest (must be 0)"
                .into(),
        );
    }
    if let Some(effective) = receipt
        .get("effective_rustc_args")
        .and_then(|v| v.as_array())
    {
        let effective: Vec<String> = effective
            .iter()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect();
        if preparation_cache::normalize_rustc_args(&effective)
            != preparation_cache::normalize_rustc_args(&parsed.rustc_args)
        {
            return Err(
                "Gen1 preparation receipt effective_rustc_args does not match compile.manifest"
                    .into(),
            );
        }
    } else {
        return Err("Gen1 preparation receipt is missing effective_rustc_args".into());
    }
    if receipt.get("comparison_only").and_then(|v| v.as_bool()) != Some(false) {
        return Err(
            "Gen1 preparation receipt comparison_only must be false for a public mode".into(),
        );
    }
    let normalized = preparation_cache::normalize_rustc_args(&parsed.rustc_args);
    match expected {
        Gen1Mode::Debug => {
            if !normalized.is_empty() {
                return Err("debug preparation must not record rustc codegen arguments".into());
            }
        }
        Gen1Mode::Release => {
            for required in ["opt-level=3", "debug-assertions=yes", "overflow-checks=yes"] {
                let option = required.split_once('=').unwrap().0;
                let mut values = normalized
                    .iter()
                    .map(|arg| arg.strip_prefix("-C").unwrap_or(arg))
                    .filter(|arg| arg.split_once('=').is_some_and(|(name, _)| name == option));
                if values.next() != Some(required) || values.next().is_some() {
                    return Err(format!(
                        "release preparation effective rustc arguments are missing fixed `{required}`"
                    ));
                }
            }
            let mut policy = vec![
                "--edition",
                "2021",
                "-C",
                "opt-level=3",
                "-C",
                "debug-assertions=yes",
                "-C",
                "overflow-checks=yes",
            ];
            if WINDOWS_MSVC {
                policy.extend_from_slice(WINDOWS_RUSTC_FLAGS);
            }
            if normalized != policy {
                return Err("release arguments conflict with fixed codegen policy".into());
            }
            if let Some(raw) = receipt.get("rustc_args") {
                if *raw != serde_json::json!(parsed.rustc_args) {
                    return Err("release receipt rustc_args mismatch".into());
                }
            }
        }
    }
    let key = parsed.key.clone().unwrap_or_default();
    let tools = preparation_cache::verified_tools(root, Some(&key), Some(expected.as_str()))
        .map_err(|err| format!("Gen1 tools admission: {err}"))?;
    if parsed.native_id.is_some() {
        if receipt["compiler_bytes"] != bytes.len() {
            return Err("native compiler size mismatch".into());
        }
        native_identity::check_encoding(&receipt_text, &receipt)?;
        for (name, record) in [("bridge", &tools.bridge), ("worker", &tools.worker)] {
            let rec = &receipt["tools"][name];
            if rec["digest"] != record.digest
                || rec["bytes"] != record.bytes_len
                || rec["source"] != record.source
                || rec["kind"] != record.kind
                || rec["protocol"] != serde_json::json!(record.protocol)
            {
                return Err(format!("native tool receipt mismatch: {name}"));
            }
        }
    }
    native_identity::check_receipt(&parsed, &receipt, None, false)?;
    Ok((exe, parsed))
}

pub fn admit_compile_from_with_mode(
    root: &Path,
    expected_mode: Option<Gen1Mode>,
) -> Result<PathBuf, String> {
    admit_preparation(root, expected_mode).map(|(exe, _)| exe)
}

pub fn admit_compile_from(root: &Path) -> Result<PathBuf, String> {
    admit_compile_from_with_mode(root, expected_mode_from_env()?)
}

// Intern paths only. No successful admission or failure may outlive the files.
type PreparedCache = Mutex<HashMap<PathBuf, &'static Path>>;

fn prepared_cached_at(
    cache: &OnceLock<PreparedCache>,
    root: PathBuf,
    expected: Option<Gen1Mode>,
    executable: &str,
) -> Result<&'static Path, String> {
    if !root.is_absolute() {
        return Err("preparation directory must be an absolute preparation directory".into());
    }
    let (compile, _) = admit_consumer(&root, expected)?;
    let path = if executable == COMPILE_EXE {
        compile
    } else {
        root.join(executable)
    };
    let mut map = cache
        .get_or_init(|| Mutex::new(HashMap::new()))
        .lock()
        .map_err(|_| "path interner poisoned".to_owned())?;
    Ok(*map
        .entry(path.clone())
        .or_insert_with(|| Box::leak(path.into_boxed_path())))
}

fn prepared_cached(
    cache: &'static OnceLock<PreparedCache>,
    executable: &str,
) -> Result<&'static Path, String> {
    let root = PathBuf::from(
        std::env::var_os("AAC1053_GEN1_DIR")
            .ok_or("prepare the Gen1 exe (prepare-gen1) and set AAC1053_GEN1_DIR")?,
    );
    prepared_cached_at(cache, root, expected_mode_from_env()?, executable)
}

static PREPARED_WORKER: OnceLock<PreparedCache> = OnceLock::new();
static PREPARED_COMPILE: OnceLock<PreparedCache> = OnceLock::new();
static PREPARED_BRIDGE: OnceLock<PreparedCache> = OnceLock::new();

/// Admit the prepared bounded corpus worker (digest-pinned in
/// `TOOLS_MANIFEST`) — the parent-side fake-worker control.
pub fn prepared_worker() -> Result<&'static Path, String> {
    prepared_cached(&PREPARED_WORKER, WORKER_EXE)
}

/// Admit the prepared machine-backend service (see `TOOLS_MANIFEST`).
pub fn prepared_bridge() -> Result<&'static Path, String> {
    prepared_cached(&PREPARED_BRIDGE, BRIDGE_EXE)
}

/// Admit the prepared whole-subject COMPILE executable (mode-checked,
/// source-bound and digest-pinned).
pub fn prepared_compile() -> Result<&'static Path, String> {
    prepared_cached(&PREPARED_COMPILE, COMPILE_EXE)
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

/// Deterministic non-zero nonce bound to the frozen boot subject fingerprint.
/// Used by Spark Linux ARM64 static ELF boot images to carry their full 32-bit
/// `expected_boot_reduction()` exit value across Linux's 8-bit waitpid channel
/// while keeping Gen2 and Gen3 Boot ELFs byte-for-byte identical.
pub fn boot_wide_exit_nonce() -> u64 {
    u64::from_le_bytes(
        gen1_fingerprint().as_bytes()[..8]
            .try_into()
            .expect("8-byte blake3 prefix"),
    ) | 1
}

/// Decode a Spark Linux ARM64 boot exit from `(raw_status, stderr)` using the
/// authenticated `MN-LANG-EXIT <nonce:016x> <bits:08x>` line when present and
/// consistent with `raw_status` (`bits as u8 as i32 == raw_status`).
pub fn decode_boot_exit(raw_status: i32, stderr: &[u8], nonce: u64) -> i32 {
    if nonce != 0 {
        let prefix = format!("MN-LANG-EXIT {nonce:016x} ");
        for raw_line in stderr.split(|b| *b == b'\n') {
            if let Ok(line) = std::str::from_utf8(raw_line.trim_ascii_end()) {
                if let Some(hex) = line.strip_prefix(&prefix) {
                    if hex.len() == 8 {
                        if let Ok(bits) = u32::from_str_radix(hex, 16) {
                            if hex == format!("{bits:08x}")
                                && bits > 255
                                && (bits as u8 as i32) == raw_status
                            {
                                return bits as i32;
                            }
                        }
                    }
                }
            }
        }
    }
    raw_status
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
    let raw_code = match run.kind {
        ExitKind::Success => 0,
        ExitKind::Failure(code) => code,
        other => return Err(format!("Gen1 boot: unexpected exit kind {other:?}")),
    };
    if SPARK {
        let stderr = run.stderr.as_deref().unwrap_or_default();
        return Ok(decode_boot_exit(raw_code, stderr, boot_wide_exit_nonce()));
    }
    Ok(raw_code)
}

#[cfg(test)]
mod preparation_cache_policy_tests {
    use super::*;

    fn temp_root(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("aac-gen1-prep-policy-{}-{tag}", std::process::id()));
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
            mode: None,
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
        assert!(matches!(
            cold,
            preparation_cache::IncrementalPolicy::Disabled
        ));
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
        assert!(matches!(
            legacy,
            preparation_cache::IncrementalPolicy::LegacyDirect(_)
        ));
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
        assert!(matches!(
            ignored,
            preparation_cache::IncrementalPolicy::Disabled
        ));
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
        assert!(matches!(
            cold_legacy,
            preparation_cache::IncrementalPolicy::Disabled
        ));
        let _ = std::fs::remove_dir_all(root);
    }
}

#[cfg(test)]
mod mode_cli_and_consumer_tests {
    use super::*;

    fn synthetic_host(extra: &[u8]) -> Vec<u8> {
        if WINDOWS_MSVC {
            return crate::pe_fixture::synthetic_pe(extra);
        }
        let total = 64 + 56 + extra.len();
        let mut bytes = vec![0u8; total];
        bytes[0..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
        bytes[16..18].copy_from_slice(&3u16.to_le_bytes());
        bytes[18..20].copy_from_slice(&183u16.to_le_bytes());
        bytes[20..24].copy_from_slice(&1u32.to_le_bytes());
        bytes[32..40].copy_from_slice(&64u64.to_le_bytes());
        bytes[40..48].copy_from_slice(&0u64.to_le_bytes());
        bytes[52..54].copy_from_slice(&64u16.to_le_bytes());
        bytes[54..56].copy_from_slice(&56u16.to_le_bytes());
        bytes[56..58].copy_from_slice(&1u16.to_le_bytes());
        bytes[58..60].copy_from_slice(&64u16.to_le_bytes());
        bytes[60..62].copy_from_slice(&0u16.to_le_bytes());
        bytes[64..68].copy_from_slice(&1u32.to_le_bytes());
        bytes[72..80].copy_from_slice(&0u64.to_le_bytes());
        bytes[96..104].copy_from_slice(&(total as u64).to_le_bytes());
        bytes[104..112].copy_from_slice(&(total as u64).to_le_bytes());
        if !extra.is_empty() {
            bytes[64 + 56..].copy_from_slice(extra);
        }
        bytes
    }

    fn args_for(mode: Gen1Mode) -> Vec<String> {
        let mut args = match mode {
            Gen1Mode::Debug => Vec::new(),
            Gen1Mode::Release => vec![
                "--edition".to_owned(),
                "2021".to_owned(),
                "-C".to_owned(),
                "opt-level=3".to_owned(),
                "-C".to_owned(),
                "debug-assertions=yes".to_owned(),
                "-C".to_owned(),
                "overflow-checks=yes".to_owned(),
            ],
        };
        if WINDOWS_MSVC && mode == Gen1Mode::Release {
            args.extend(WINDOWS_RUSTC_FLAGS.iter().map(|s| s.to_string()));
        }
        args
    }

    fn make_valid_prep(root: &Path, mode: Gen1Mode) -> PathBuf {
        let _ = std::fs::remove_dir_all(root);
        std::fs::create_dir_all(root).unwrap();
        let compiler = synthetic_host(match mode {
            Gen1Mode::Debug => b"debug-compiler",
            Gen1Mode::Release => b"release-compiler",
        });
        let bridge_bytes = synthetic_host(b"AQ01AR01");
        let worker_bytes = synthetic_host(b"gen1worker/1");
        std::fs::write(root.join(COMPILE_EXE), &compiler).unwrap();
        std::fs::write(root.join(BRIDGE_EXE), &bridge_bytes).unwrap();
        std::fs::write(root.join(WORKER_EXE), &worker_bytes).unwrap();
        let key = "a".repeat(64);
        let args = args_for(mode);
        let digest = blake3::hash(&compiler).to_hex().to_string();
        let fingerprint = compile_fingerprint().to_hex().to_string();
        let runtime = "runtime-v1";
        let tool = "tool-v1";
        let linker = "linker-v1";
        let rustc_id = match mode {
            Gen1Mode::Debug => "none",
            Gen1Mode::Release => "rustc-id-v1",
        };
        let manifest =
            preparation_cache::render_compile_manifest(&preparation_cache::CompileManifestFields {
                fingerprint: &fingerprint,
                digest: &digest,
                runtime_identity: runtime,
                tool_identity: tool,
                actual_rustc_args: &args,
                key: &key,
                purpose: mode.purpose(),
                backend: mode.backend(),
                mode: mode.as_str(),
                compile_path: mode.compile_path(),
                codegen_backend: mode.codegen_backend(),
                target: HOST_TARGET_TRIPLE,
                abi: mode.abi(),
                frontend: preparation_cache::FRONTEND_SEMANTIC_DRIVER,
                frontend_mode: preparation_cache::FRONTEND_MODE_GENERATED,
                handwritten_syntax_files: 0,
                implementation: preparation_cache::PRODUCT_IMPLEMENTATION_AXIS,
                execution_target: HOST_TARGET_TRIPLE,
                format: preparation_cache::COMPILE_MANIFEST_FORMAT,
                linker_identity: linker,
                rustc_identity_digest: rustc_id,
            });
        std::fs::write(root.join(COMPILE_MANIFEST), manifest).unwrap();
        let receipt = serde_json::json!({
            "schema": "aac-gen1-preparation/1",
            "format": preparation_cache::CACHE_FORMAT,
            "key": key,
            "mode": mode.as_str(),
            "backend": mode.backend(),
            "purpose": mode.purpose(),
            "compile_path": mode.compile_path(),
            "codegen_backend": mode.codegen_backend(),
            "target": HOST_TARGET_TRIPLE,
            "abi": mode.abi(),
            "frontend": preparation_cache::FRONTEND_SEMANTIC_DRIVER,
            "frontend_mode": preparation_cache::FRONTEND_MODE_GENERATED,
            "handwritten_syntax_files": 0,
            "implementation": preparation_cache::PRODUCT_IMPLEMENTATION_AXIS,
            "execution_target": HOST_TARGET_TRIPLE,
            "fingerprint": fingerprint,
            "compiler_digest": digest,
            "cache_scope": "gen1-compile-entry",
            "comparison_only": false,
            "runtime_identity": runtime,
            "tool_identity": tool,
            "linker_identity": linker,
            "rustc_identity_digest": rustc_id,
            "effective_rustc_args": args,
        });
        std::fs::write(
            root.join(RECEIPT_FILE),
            serde_json::to_vec_pretty(&receipt).unwrap(),
        )
        .unwrap();
        let bridge_rec = preparation_cache::ToolRecord {
            kind: preparation_cache::BRIDGE_KIND.to_owned(),
            digest: blake3::hash(&bridge_bytes).to_hex().to_string(),
            source: "fixture-bridge".to_owned(),
            protocol: Some(preparation_cache::BRIDGE_PROTOCOL.to_owned()),
            bytes_len: bridge_bytes.len() as u64,
        };
        let worker_rec = preparation_cache::ToolRecord {
            kind: preparation_cache::WORKER_KIND.to_owned(),
            digest: blake3::hash(&worker_bytes).to_hex().to_string(),
            source: "fixture-worker".to_owned(),
            protocol: Some(preparation_cache::WORKER_PROTOCOL.to_owned()),
            bytes_len: worker_bytes.len() as u64,
        };
        let tools = preparation_cache::render_tools_manifest(
            &bridge_rec,
            &worker_rec,
            &key,
            mode.as_str(),
            mode.compile_path(),
            mode.codegen_backend(),
        );
        std::fs::write(root.join(TOOLS_MANIFEST), tools).unwrap();
        root.join(COMPILE_EXE)
    }

    fn replace_index(text: &str, index: usize, value: &str) -> String {
        let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
        lines[index] = value.to_owned();
        lines.join("\n") + "\n"
    }

    fn replace_field(text: &str, field: &str, value: &str) -> String {
        let mut out = Vec::new();
        let mut changed = false;
        for line in text.lines() {
            if line.split_once('=').is_some_and(|(name, _)| name == field) {
                out.push(format!("{field}={value}"));
                changed = true;
            } else {
                out.push(line.to_owned());
            }
        }
        assert!(changed, "field {field} not replaced");
        out.join("\n") + "\n"
    }

    fn args(values: &[&str]) -> Vec<OsString> {
        values.iter().map(|s| OsString::from(*s)).collect()
    }

    #[test]
    fn mode_parse_accepts_only_debug_and_release() {
        assert_eq!(Gen1Mode::parse("debug").unwrap(), Gen1Mode::Debug);
        assert_eq!(Gen1Mode::parse("release").unwrap(), Gen1Mode::Release);
        for bad in ["fast", "dev", "baseline", "baseline-a2r", "debug2", "", " "] {
            let err = Gen1Mode::parse(bad).unwrap_err();
            assert!(err.contains("unknown Gen1 build mode"), "{bad}: {err}");
        }
        assert_eq!(Gen1Mode::Debug.compile_path(), "direct-ac");
        assert_eq!(Gen1Mode::Debug.codegen_backend(), "cranelift");
        assert_eq!(Gen1Mode::Debug.backend(), "direct-ac");
        assert_eq!(Gen1Mode::Release.compile_path(), "a2r");
        assert_eq!(Gen1Mode::Release.codegen_backend(), "rustc-llvm");
        assert_eq!(Gen1Mode::Release.backend(), "a2r");
    }

    #[test]
    fn prepare_cli_defaults_and_rejects_conflicts_and_unknown_modes() {
        let out = scratch_root().join("prep-out").display().to_string();
        let cache = scratch_root().join("prep-cache").display().to_string();
        match parse_prepare_cli(args(&[&out])).unwrap() {
            PrepareCliAction::Run(cli) => {
                assert_eq!(cli.mode, None, "omitted mode is resolved to debug by Spark");
                assert!(!cli.cold);
                assert_eq!(cli.cache_dir, None);
            }
            other => panic!("unexpected {other:?}"),
        }
        match parse_prepare_cli(args(&[
            "--mode",
            "debug",
            "--cache-dir",
            &cache,
            "--cold",
            &out,
        ]))
        .unwrap()
        {
            PrepareCliAction::Run(cli) => {
                assert_eq!(cli.mode, Some(Gen1Mode::Debug));
                assert!(cli.cold);
                assert_eq!(cli.cache_dir, Some(PathBuf::from(&cache)));
            }
            other => panic!("unexpected {other:?}"),
        }
        match parse_prepare_cli(args(&["--mode", "release", &out])).unwrap() {
            PrepareCliAction::Run(cli) => assert_eq!(cli.mode, Some(Gen1Mode::Release)),
            other => panic!("unexpected {other:?}"),
        }
        for bad in ["fast", "dev", "baseline", "unknown"] {
            let err = parse_prepare_cli(args(&["--mode", bad, &out])).unwrap_err();
            assert!(err.contains("unknown Gen1 build mode"), "{bad}: {err}");
        }
        let err =
            parse_prepare_cli(args(&["--mode", "debug", "--mode", "release", &out])).unwrap_err();
        assert!(err.contains("conflicting --mode"), "{err}");
        let err =
            parse_prepare_cli(args(&["--mode", "debug", "--mode", "debug", &out])).unwrap_err();
        assert!(err.contains("conflicting --mode"), "{err}");
        let err = parse_prepare_cli(args(&["--mode", &out])).unwrap_err();
        assert!(err.contains("unknown Gen1 build mode"), "{err}");
        let err = parse_prepare_cli(args(&["--mode"])).unwrap_err();
        assert!(
            err.contains("--mode requires `debug` or `release`"),
            "{err}"
        );
        let err = parse_prepare_cli(args(&["--mode", "--cold", &out])).unwrap_err();
        assert!(err.contains("unknown Gen1 build mode `--cold`"), "{err}");
        let err = parse_prepare_cli(args(&["--bogus", &out])).unwrap_err();
        assert!(err.contains("unknown prepare-gen1 option"), "{err}");
        let err = parse_prepare_cli(args(&["relative-out"])).unwrap_err();
        assert!(err.contains("new absolute preparation directory"), "{err}");
        let err = parse_prepare_cli(args(&["--cache-dir", "relative", &out])).unwrap_err();
        assert!(
            err.contains("--cache-dir requires an absolute path"),
            "{err}"
        );
        assert!(matches!(
            parse_prepare_cli(args(&["--help"])).unwrap(),
            PrepareCliAction::Help
        ));
    }

    #[test]
    fn consumer_admission_accepts_both_modes_and_rejects_single_field_mixups() {
        let root = tempfile_dir("admit-modes");
        for (mode, other) in [
            (Gen1Mode::Debug, Gen1Mode::Release),
            (Gen1Mode::Release, Gen1Mode::Debug),
        ] {
            let dir = root.join(mode.as_str());
            make_valid_prep(&dir, mode);
            let accepted = admit_compile_from_with_mode(&dir, Some(mode)).unwrap();
            assert_eq!(accepted, dir.join(COMPILE_EXE));
            admit_compile_from_with_mode(&dir, None).unwrap();
            let err = admit_compile_from_with_mode(&dir, Some(other)).unwrap_err();
            assert!(err.contains("does not match expected"), "{err}");
        }
        let debug_dir = root.join("debug");
        let release_dir = root.join("release");
        let manifest = std::fs::read_to_string(debug_dir.join(COMPILE_MANIFEST)).unwrap();

        let cases: Vec<(&str, String, &str)> = vec![
            (
                "single mode swap",
                replace_field(&manifest, "mode", "release"),
                "does not match",
            ),
            (
                "compile path swap",
                replace_field(&manifest, "compile_path", "a2r"),
                "compile_path",
            ),
            (
                "backend swap",
                replace_field(&manifest, "backend", "a2r"),
                "backend",
            ),
            (
                "codegen backend swap",
                replace_field(&manifest, "codegen_backend", "rustc-llvm"),
                "codegen_backend",
            ),
            (
                "target swap",
                replace_field(&manifest, "target", "x86_64"),
                "target",
            ),
            (
                "abi swap",
                replace_field(&manifest, "abi", "other-abi"),
                "abi",
            ),
            (
                "purpose swap",
                replace_field(&manifest, "purpose", "a2r-compile-entry"),
                "purpose",
            ),
            (
                "runtime identity swap",
                replace_index(&manifest, 2, "runtime-v2"),
                "runtime_identity",
            ),
            (
                "tool identity swap",
                replace_index(&manifest, 3, "tool-v2"),
                "tool_identity",
            ),
            (
                "linker identity swap",
                replace_field(&manifest, "linker_identity", "linker-v2"),
                "linker_identity",
            ),
            (
                "rustc identity swap",
                replace_field(&manifest, "rustc_identity_digest", "rustc-v2"),
                "rustc_identity_digest",
            ),
            (
                "non-public baseline mode",
                replace_field(&manifest, "mode", "baseline-a2r"),
                "non-public mode",
            ),
        ];
        for (label, tampered, needle) in cases {
            std::fs::write(debug_dir.join(COMPILE_MANIFEST), tampered).unwrap();
            let err = admit_compile_from_with_mode(&debug_dir, None).unwrap_err();
            assert!(
                err.contains(needle),
                "{label}: expected `{needle}` in {err}"
            );
        }
        // Stale fingerprint and forged executable digest.
        let lines: Vec<String> = manifest.lines().map(str::to_owned).collect();
        let mut stale = lines.clone();
        stale[0] = "0".repeat(64);
        std::fs::write(debug_dir.join(COMPILE_MANIFEST), stale.join("\n") + "\n").unwrap();
        let err = admit_compile_from_with_mode(&debug_dir, None).unwrap_err();
        assert!(err.contains("stale"), "{err}");
        let mut bad_digest = lines.clone();
        bad_digest[1] = "0".repeat(64);
        std::fs::write(
            debug_dir.join(COMPILE_MANIFEST),
            bad_digest.join("\n") + "\n",
        )
        .unwrap();
        let err = admit_compile_from_with_mode(&debug_dir, None).unwrap_err();
        assert!(err.contains("digest differs"), "{err}");
        std::fs::write(debug_dir.join(COMPILE_MANIFEST), &manifest).unwrap();

        // Old two-line manifest must never stand in for a public mode.
        std::fs::write(
            debug_dir.join(COMPILE_MANIFEST),
            format!("{}\n{}\n", lines[0], lines[1]),
        )
        .unwrap();
        let err = admit_compile_from_with_mode(&debug_dir, None).unwrap_err();
        assert!(err.contains("unsupported Gen1 manifest format"), "{err}");
        std::fs::write(debug_dir.join(COMPILE_MANIFEST), &manifest).unwrap();

        // Receipt missing or inconsistent.
        let receipt_text = std::fs::read_to_string(debug_dir.join(RECEIPT_FILE)).unwrap();
        let mut receipt_value: serde_json::Value = serde_json::from_str(&receipt_text).unwrap();
        std::fs::remove_file(debug_dir.join(RECEIPT_FILE)).unwrap();
        let err = admit_compile_from_with_mode(&debug_dir, None).unwrap_err();
        assert!(err.contains("receipt"), "{err}");
        receipt_value["mode"] = serde_json::json!("release");
        std::fs::write(
            debug_dir.join(RECEIPT_FILE),
            serde_json::to_vec_pretty(&receipt_value).unwrap(),
        )
        .unwrap();
        let err = admit_compile_from_with_mode(&debug_dir, None).unwrap_err();
        assert!(err.contains("receipt mode"), "{err}");
        std::fs::write(debug_dir.join(RECEIPT_FILE), &receipt_text).unwrap();
        for (field, value, needle) in [
            ("frontend", "other-frontend", "receipt frontend"),
            ("implementation", "race", "receipt implementation"),
            ("execution_target", "x86_64", "receipt execution_target"),
            ("cache_scope", "other", "receipt cache_scope"),
        ] {
            let mut receipt_value: serde_json::Value = serde_json::from_str(&receipt_text).unwrap();
            receipt_value[field] = serde_json::json!(value);
            std::fs::write(
                debug_dir.join(RECEIPT_FILE),
                serde_json::to_vec_pretty(&receipt_value).unwrap(),
            )
            .unwrap();
            let err = admit_compile_from_with_mode(&debug_dir, None).unwrap_err();
            assert!(err.contains(needle), "{field}: {err}");
        }
        let mut receipt_value: serde_json::Value = serde_json::from_str(&receipt_text).unwrap();
        receipt_value["effective_rustc_args"] = serde_json::json!(["-C", "opt-level=0"]);
        std::fs::write(
            debug_dir.join(RECEIPT_FILE),
            serde_json::to_vec_pretty(&receipt_value).unwrap(),
        )
        .unwrap();
        let err = admit_compile_from_with_mode(&debug_dir, None).unwrap_err();
        assert!(err.contains("effective_rustc_args"), "{err}");
        std::fs::write(debug_dir.join(RECEIPT_FILE), &receipt_text).unwrap();

        // Debug must not record rustc codegen arguments; release must carry
        // the fixed measured opt-level=3 policy.
        let mut bad_debug = replace_field(&manifest, "rustc_args_json", r#"["-C","opt-level=3"]"#);
        bad_debug = replace_field(&bad_debug, "rustc_args", "-C opt-level=3");
        std::fs::write(debug_dir.join(COMPILE_MANIFEST), bad_debug).unwrap();
        let mut receipt_value: serde_json::Value = serde_json::from_str(&receipt_text).unwrap();
        receipt_value["effective_rustc_args"] = serde_json::json!(["-C", "opt-level=3"]);
        std::fs::write(
            debug_dir.join(RECEIPT_FILE),
            serde_json::to_vec_pretty(&receipt_value).unwrap(),
        )
        .unwrap();
        let err = admit_compile_from_with_mode(&debug_dir, None).unwrap_err();
        assert!(
            err.contains("debug preparation must not record rustc codegen arguments"),
            "{err}"
        );
        std::fs::write(debug_dir.join(COMPILE_MANIFEST), &manifest).unwrap();
        std::fs::write(debug_dir.join(RECEIPT_FILE), &receipt_text).unwrap();

        let release_manifest = std::fs::read_to_string(release_dir.join(COMPILE_MANIFEST)).unwrap();
        let release_receipt = std::fs::read_to_string(release_dir.join(RECEIPT_FILE)).unwrap();
        std::fs::write(
            release_dir.join(COMPILE_MANIFEST),
            release_manifest.replace("opt-level=3", "opt-level=2"),
        )
        .unwrap();
        let mut rv: serde_json::Value = serde_json::from_str(&release_receipt).unwrap();
        rv["effective_rustc_args"][3] = serde_json::json!("opt-level=2");
        std::fs::write(
            release_dir.join(RECEIPT_FILE),
            serde_json::to_vec_pretty(&rv).unwrap(),
        )
        .unwrap();
        let err = admit_compile_from_with_mode(&release_dir, Some(Gen1Mode::Release)).unwrap_err();
        assert!(err.contains("missing fixed `opt-level=3`"), "{err}");
        let mut overridden: serde_json::Value = serde_json::from_str(&release_receipt).unwrap();
        let args = overridden["effective_rustc_args"].as_array_mut().unwrap();
        args.push(serde_json::json!("--codegen=opt-level=2"));
        let raw = release_manifest
            .lines()
            .map(|line| {
                if line.starts_with("rustc_args_json=") {
                    format!("rustc_args_json={}", serde_json::to_string(args).unwrap())
                } else if line.starts_with("rustc_args=") {
                    format!("{line} --codegen=opt-level=2")
                } else {
                    line.to_owned()
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        std::fs::write(release_dir.join(COMPILE_MANIFEST), raw).unwrap();
        std::fs::write(
            release_dir.join(RECEIPT_FILE),
            serde_json::to_vec_pretty(&overridden).unwrap(),
        )
        .unwrap();
        let err = admit_compile_from_with_mode(&release_dir, Some(Gen1Mode::Release)).unwrap_err();
        assert!(err.contains("fixed codegen policy"), "{err}");
        std::fs::write(release_dir.join(COMPILE_MANIFEST), release_manifest).unwrap();
        std::fs::write(release_dir.join(RECEIPT_FILE), release_receipt).unwrap();
        admit_compile_from_with_mode(&release_dir, Some(Gen1Mode::Release)).unwrap();

        // Tool manifest / worker digest mixups.
        let tools = std::fs::read_to_string(debug_dir.join(TOOLS_MANIFEST)).unwrap();
        let mut tool_lines: Vec<String> = tools.lines().map(str::to_owned).collect();
        tool_lines[4] = "f".repeat(64);
        std::fs::write(debug_dir.join(TOOLS_MANIFEST), tool_lines.join("\n") + "\n").unwrap();
        let err = admit_compile_from_with_mode(&debug_dir, None).unwrap_err();
        assert!(err.contains("worker executable digest"), "{err}");
        let mut wrong_mode_tools = tools.lines().map(str::to_owned).collect::<Vec<_>>();
        let mode_line = wrong_mode_tools
            .iter()
            .position(|line| line.starts_with("mode "))
            .unwrap();
        wrong_mode_tools[mode_line] = "mode release".into();
        std::fs::write(
            debug_dir.join(TOOLS_MANIFEST),
            wrong_mode_tools.join("\n") + "\n",
        )
        .unwrap();
        let err = admit_compile_from_with_mode(&debug_dir, None).unwrap_err();
        assert!(
            err.contains("compile_path does not match its mode"),
            "{err}"
        );
        std::fs::write(debug_dir.join(TOOLS_MANIFEST), tools).unwrap();
        admit_compile_from_with_mode(&debug_dir, None).unwrap();
        admit_compile_from_with_mode(&release_dir, Some(Gen1Mode::Release)).unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn process_cache_is_keyed_by_directory_and_expected_mode() {
        let root = tempfile_dir("prep-cached-key");
        let debug_dir = root.join("debug");
        let release_dir = root.join("release");
        make_valid_prep(&debug_dir, Gen1Mode::Debug);
        make_valid_prep(&release_dir, Gen1Mode::Release);
        let cache: OnceLock<PreparedCache> = OnceLock::new();
        let p1 = prepared_cached_at(&cache, debug_dir.clone(), None, COMPILE_EXE).unwrap();
        let p2 = prepared_cached_at(&cache, release_dir.clone(), None, COMPILE_EXE).unwrap();
        assert_eq!(p1, debug_dir.join(COMPILE_EXE));
        assert_eq!(p2, release_dir.join(COMPILE_EXE));
        assert_ne!(
            p1, p2,
            "a previous directory must never masquerade as the current one"
        );
        let err = prepared_cached_at(
            &cache,
            debug_dir.clone(),
            Some(Gen1Mode::Release),
            COMPILE_EXE,
        )
        .unwrap_err();
        assert!(err.contains("does not match expected"), "{err}");
        // Re-reading the same combination must re-admit before reusing a path.
        let p1_again = prepared_cached_at(&cache, debug_dir, None, COMPILE_EXE).unwrap();
        assert_eq!(p1, p1_again);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn missing_tool_probes_report_original_failures_without_fallback() {
        let _guard = ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let saved_linker = std::env::var_os("ACE_LINUX_ELF_LINKER");
        let saved_rustc = std::env::var_os("RUSTC");
        std::env::remove_var("ACE_LINUX_ELF_LINKER");
        let err = probe_direct_linker().unwrap_err();
        assert!(
            err.contains("PREPARATION_REQUIRED: ACE_LINUX_ELF_LINKER is unset"),
            "{err}"
        );
        std::env::set_var("ACE_LINUX_ELF_LINKER", "relative/ld.lld");
        let err = probe_direct_linker().unwrap_err();
        assert!(err.contains("missing or nonabsolute ELF linker"), "{err}");
        #[cfg(unix)]
        {
            std::env::set_var("ACE_LINUX_ELF_LINKER", "/bin/false");
            let err = probe_direct_linker().unwrap_err();
            assert!(err.contains("read ELF linker identity"), "{err}");
        }
        std::env::set_var("RUSTC", "/definitely/missing/rustc");
        let err = probe_build_tools().unwrap_err();
        assert!(err.contains("was not found"), "{err}");
        // The native Rust test harness rejects rustc's -vV. This exercises
        // a real nonzero exit separately from the missing-file probe.
        #[cfg(windows)]
        std::env::set_var("RUSTC", std::env::current_exe().unwrap());
        #[cfg(not(windows))]
        std::env::set_var("RUSTC", "/bin/false");
        let err = probe_build_tools().unwrap_err();
        assert!(err.contains("read tool identity"), "{err}");
        match saved_linker {
            Some(v) => std::env::set_var("ACE_LINUX_ELF_LINKER", v),
            None => std::env::remove_var("ACE_LINUX_ELF_LINKER"),
        }
        match saved_rustc {
            Some(v) => std::env::set_var("RUSTC", v),
            None => std::env::remove_var("RUSTC"),
        }
    }

    #[test]
    fn plan1508_generated_frontend_closure_and_admission_controls() {
        let boot_mods = gen1_modules();
        let compile_mods = gen1_compile_modules();
        assert_eq!(
            handwritten_syntax_file_count(&boot_mods),
            0,
            "gen1_modules() must contain 0 handwritten syntax files"
        );
        assert_eq!(
            handwritten_syntax_file_count(&compile_mods),
            0,
            "gen1_compile_modules() must contain 0 handwritten syntax files"
        );
        verify_generated_frontend_closure(&boot_mods)
            .expect("gen1_modules must satisfy generated-auto-av closure");
        verify_generated_frontend_closure(&compile_mods)
            .expect("gen1_compile_modules must satisfy generated-auto-av closure");

        // Tampering with frontend_mode or handwritten_syntax_files in manifest or receipt must fail closed.
        let dir = tempfile_dir("prep-frontend-tamper");
        make_valid_prep(&dir, Gen1Mode::Release);
        admit_compile_from_with_mode(&dir, Some(Gen1Mode::Release))
            .expect("clean generated-auto-av prep must be admitted");

        let manifest_path = dir.join(COMPILE_MANIFEST);
        let good_manifest = std::fs::read_to_string(&manifest_path).unwrap();
        let bad_mode_manifest = good_manifest.replace(
            "frontend_mode=generated-auto-av",
            "frontend_mode=handwritten",
        );
        std::fs::write(&manifest_path, &bad_mode_manifest).unwrap();
        let err = admit_compile_from_with_mode(&dir, Some(Gen1Mode::Release)).unwrap_err();
        assert!(err.contains("frontend_mode"), "{err}");

        let bad_hw_manifest =
            good_manifest.replace("handwritten_syntax_files=0", "handwritten_syntax_files=1");
        std::fs::write(&manifest_path, &bad_hw_manifest).unwrap();
        let err = admit_compile_from_with_mode(&dir, Some(Gen1Mode::Release)).unwrap_err();
        assert!(err.contains("handwritten_syntax_files"), "{err}");

        std::fs::write(&manifest_path, &good_manifest).unwrap();
        let receipt_path = dir.join(preparation_cache::RECEIPT_FILE);
        let good_receipt = std::fs::read_to_string(&receipt_path).unwrap();
        let bad_receipt = good_receipt.replace(
            "\"handwritten_syntax_files\": 0",
            "\"handwritten_syntax_files\": 5",
        );
        std::fs::write(&receipt_path, &bad_receipt).unwrap();
        let err = admit_compile_from_with_mode(&dir, Some(Gen1Mode::Release)).unwrap_err();
        assert!(err.contains("handwritten_syntax_files"), "{err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    static ENV_LOCK: Mutex<()> = Mutex::new(());

    fn tempfile_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "aac-gen1-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
}
