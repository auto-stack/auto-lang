//! PLAN-1181: target-aware Linux ELF builder for direct AC ordinary-language
//! and scalar diagnostic cases. Consumes the exact same front door, lowering,
//! admission, and `mn.source-diagnostic/1` snapshot as `MnDriver::request_language`,
//! emits System V ELF objects, links freestanding static ELF64 executables with
//! `link_elf_with_libs`, and audits every produced ELF for zero dynamic dependencies.

use crate::collections_lower::{self, ExitMode, WrapperKnobs};
use crate::driver::{self, collections};
use crate::gen1_codegen;
use crate::gen1_trace as detail;
use crate::link_driver::{self, ObjectInput};
use crate::mn_target::{MnOsTarget, TargetDesc};
use crate::source_diagnostics as sd;
use crate::{config, console, emit, linux_support, platform_io_linux, symbols, MnError};
use ace_av_core::contract::fnv1a64;
use ace_av_core::mir::{MirInstr, MirModule, MirType};
use ace_av_core::mir_verify::MirVerifyError;
use ace_av_core::verify_mir;
use serde::Serialize;
use std::path::Path;

#[derive(Debug, Serialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum LinuxAcBuildOutcome {
    Ready {
        /// In-process launch identity for the admitted ARM image. The
        /// existing x86 worker JSON contract stays byte-for-byte unchanged.
        #[serde(skip)]
        link: Option<link_driver::ElfLink>,
        arm: String,
        elf_path: String,
        lang_error: bool,
        lang_nonce_hex: String,
        target: String,
        abi: String,
    },
    Diagnosed {
        code: String,
        message: String,
        source_error: Option<sd::SourceDiagnosticSnapshot>,
    },
    Error {
        code: String,
        message: String,
    },
}

/// PLAN-1448: staged observation of the direct AC -> MIR -> Cranelift ->
/// ARM64 ELF route. The public build outcome stays unchanged; callers that
/// need per-stage timings, actual grants and the first refusing stage pass
/// one of these through the `*_traced` entry points.
#[derive(Debug, Default, Clone, Serialize)]
pub struct DirectAcTrace {
    pub last_stage: String,
    pub requested_caps: Vec<String>,
    pub granted_caps: Vec<String>,
    pub host_imports: Vec<String>,
    pub unit_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub isa_readback: Option<gen1_codegen::Readback>,
    pub lowering_ms: u64,
    pub authorize_ms: u64,
    pub units_admit_ms: u64,
    pub emit_ms: u64,
    pub link_ms: u64,
}

pub fn build_direct_ac_linux(
    recipe: &str,
    src: &str,
    entry: &str,
    caps: &[String],
    workdir: &Path,
    out_elf: &Path,
    text_lib_linux: &Path,
    collections_lib_linux: &Path,
    lang_nonce: u64,
) -> LinuxAcBuildOutcome {
    build_direct_ac_linux_with_path(
        recipe,
        src,
        "mn.at",
        entry,
        caps,
        workdir,
        out_elf,
        text_lib_linux,
        collections_lib_linux,
        lang_nonce,
    )
}

/// PLAN-1261: `build_direct_ac_linux` with explicit module virtual path
/// (preserving `.as` auto-script dialect vs `.at`, matching Windows `mn-worker`).
#[allow(clippy::too_many_arguments)]
pub fn build_direct_ac_linux_with_path(
    recipe: &str,
    src: &str,
    module_path: &str,
    entry: &str,
    caps: &[String],
    workdir: &Path,
    out_elf: &Path,
    text_lib_linux: &Path,
    collections_lib_linux: &Path,
    lang_nonce: u64,
) -> LinuxAcBuildOutcome {
    build_direct_ac_linux_with_sched(
        recipe,
        src,
        module_path,
        entry,
        caps,
        workdir,
        out_elf,
        text_lib_linux,
        collections_lib_linux,
        None,
        lang_nonce,
    )
}

/// PLAN-1267: `build_direct_ac_linux_with_path` with optional Linux scheduler
/// static library (`libac_sched_runtime.a`) for `17_async` tasks/actors.
#[allow(clippy::too_many_arguments)]
pub fn build_direct_ac_linux_with_sched(
    recipe: &str,
    src: &str,
    module_path: &str,
    entry: &str,
    caps: &[String],
    workdir: &Path,
    out_elf: &Path,
    text_lib_linux: &Path,
    collections_lib_linux: &Path,
    sched_lib_linux: Option<&Path>,
    lang_nonce: u64,
) -> LinuxAcBuildOutcome {
    build_direct_ac_linux_with_foreign(
        recipe,
        src,
        module_path,
        entry,
        caps,
        workdir,
        out_elf,
        text_lib_linux,
        collections_lib_linux,
        sched_lib_linux,
        None,
        &[],
        lang_nonce,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn build_direct_ac_linux_with_foreign(
    recipe: &str,
    src: &str,
    module_path: &str,
    entry: &str,
    caps: &[String],
    workdir: &Path,
    out_elf: &Path,
    text_lib_linux: &Path,
    collections_lib_linux: &Path,
    sched_lib_linux: Option<&Path>,
    foreign: Option<&ace_av::foreign_source::ForeignSpec>,
    extra_libs: &[std::path::PathBuf],
    lang_nonce: u64,
) -> LinuxAcBuildOutcome {
    build_source(
        TargetDesc::LINUX_X86_64,
        recipe,
        src,
        module_path,
        entry,
        caps,
        workdir,
        out_elf,
        text_lib_linux,
        collections_lib_linux,
        sched_lib_linux,
        foreign,
        extra_libs,
        lang_nonce,
    )
}

#[allow(clippy::too_many_arguments)]
fn build_source(
    target: TargetDesc,
    recipe: &str,
    src: &str,
    module_path: &str,
    entry: &str,
    caps: &[String],
    workdir: &Path,
    out_elf: &Path,
    text_lib_linux: &Path,
    collections_lib_linux: &Path,
    sched_lib_linux: Option<&Path>,
    foreign: Option<&ace_av::foreign_source::ForeignSpec>,
    extra_libs: &[std::path::PathBuf],
    lang_nonce: u64,
) -> LinuxAcBuildOutcome {
    if src.len() > config::MAX_INPUT_BYTES {
        return oversized(src.len());
    }
    match recipe {
        "ac/mir-native-scalar-v1" => {
            let compiled = match driver::compile_escalating(src, caps) {
                Ok(c) => c,
                Err(failure) => return diagnosed(src, module_path, failure),
            };
            let snapshot = fnv1a64(src.as_bytes());
            let arm = compiled.arm();
            build_module_elf(
                target,
                compiled.checked(),
                src,
                module_path,
                snapshot,
                entry,
                workdir,
                out_elf,
                text_lib_linux,
                collections_lib_linux,
                sched_lib_linux,
                extra_libs,
                None,
                lang_nonce,
                arm,
            )
        }
        "ac/mir-native-language-v1" => {
            let mut foreign_libs: Vec<std::path::PathBuf> = Vec::new();
            let mut foreign_admitted: Option<ace_foreign_contract::manual::AdmittedForeign> = None;
            let compiled = if let Some(spec) = foreign {
                #[cfg(any(windows, all(target_os = "linux", target_env = "gnu")))]
                {
                    let artifacts = match ace_av::foreign_source::load_provider_for_native(spec) {
                        Ok(a) => a,
                        Err(e) => {
                            return LinuxAcBuildOutcome::Error {
                                code: "mn.foreign.prepared".into(),
                                message: e.to_string(),
                            };
                        }
                    };
                    let manifest = artifacts.admitted.manifest();
                    let expected_abi =
                        ace_foreign_contract::plan::ProviderAbi::for_target(target.triple());
                    if expected_abi.is_none_or(|abi| {
                        manifest.target != abi.target() || manifest.callconv != abi.callconv()
                    }) || artifacts.import_lib.extension().and_then(|v| v.to_str()) != Some("a")
                    {
                        return LinuxAcBuildOutcome::Error {
                            code: "mn.foreign.target".into(),
                            message: format!(
                                "expected {} provider and static archive",
                                target.triple()
                            ),
                        };
                    }
                    if target == TargetDesc::LINUX_AARCH64 {
                        if let Err(err) = target.require_runtime_library(&artifacts.import_lib) {
                            return LinuxAcBuildOutcome::Error {
                                code: err.code(),
                                message: err.message(),
                            };
                        }
                    }
                    foreign_libs.push(artifacts.import_lib);
                    foreign_admitted = Some(artifacts.admitted);
                    match driver::compile_language_foreign(
                        src,
                        module_path,
                        caps,
                        foreign_admitted.as_ref().expect("just set"),
                    ) {
                        Ok(c) => c,
                        Err(failure) => return diagnosed(src, module_path, failure),
                    }
                }
                #[cfg(not(any(windows, all(target_os = "linux", target_env = "gnu"))))]
                {
                    let _ = spec;
                    return LinuxAcBuildOutcome::Error {
                        code: "mn.foreign.platform".into(),
                        message:
                            "Linux AC foreign preparation requires a Windows or GNU Linux host"
                                .into(),
                    };
                }
            } else {
                match driver::compile_language(src, module_path, caps) {
                    Ok(c) => c,
                    Err(failure) => return diagnosed(src, module_path, failure),
                }
            };
            foreign_libs.extend_from_slice(extra_libs);
            let snapshot = fnv1a64(src.as_bytes());
            let arm = compiled.arm();
            build_module_elf(
                target,
                compiled.checked(),
                src,
                module_path,
                snapshot,
                entry,
                workdir,
                out_elf,
                text_lib_linux,
                collections_lib_linux,
                sched_lib_linux,
                &foreign_libs,
                foreign_admitted.as_ref(),
                lang_nonce,
                arm,
            )
        }
        other => LinuxAcBuildOutcome::Error {
            code: "mn.worker.request".into(),
            message: format!("unsupported direct AC recipe `{other}`"),
        },
    }
}

/// PLAN-1251: the multi-file twin of `build_direct_ac_linux`. The entry
/// source and its sibling modules ride exactly the `project` map the Windows
/// parent hands `mn-worker` (`request_language_project`): the same project
/// front door, language lowering, ELF emission and link as the single-file
/// path.
#[allow(clippy::too_many_arguments)]
pub fn build_direct_ac_linux_project(
    entry_path: &str,
    files: std::collections::BTreeMap<String, String>,
    entry: &str,
    caps: &[String],
    workdir: &Path,
    out_elf: &Path,
    text_lib_linux: &Path,
    collections_lib_linux: &Path,
    lang_nonce: u64,
) -> LinuxAcBuildOutcome {
    build_direct_ac_linux_project_with_sched(
        entry_path,
        files,
        entry,
        caps,
        workdir,
        out_elf,
        text_lib_linux,
        collections_lib_linux,
        None,
        lang_nonce,
    )
}

/// PLAN-1267: multi-file twin with optional Linux scheduler runtime staticlib.
#[allow(clippy::too_many_arguments)]
pub fn build_direct_ac_linux_project_with_sched(
    entry_path: &str,
    files: std::collections::BTreeMap<String, String>,
    entry: &str,
    caps: &[String],
    workdir: &Path,
    out_elf: &Path,
    text_lib_linux: &Path,
    collections_lib_linux: &Path,
    sched_lib_linux: Option<&Path>,
    lang_nonce: u64,
) -> LinuxAcBuildOutcome {
    build_project(
        TargetDesc::LINUX_X86_64,
        entry_path,
        files,
        entry,
        caps,
        workdir,
        out_elf,
        text_lib_linux,
        collections_lib_linux,
        sched_lib_linux,
        lang_nonce,
    )
}

#[allow(clippy::too_many_arguments)]
fn build_project(
    target: TargetDesc,
    entry_path: &str,
    files: std::collections::BTreeMap<String, String>,
    entry: &str,
    caps: &[String],
    workdir: &Path,
    out_elf: &Path,
    text_lib_linux: &Path,
    collections_lib_linux: &Path,
    sched_lib_linux: Option<&Path>,
    lang_nonce: u64,
) -> LinuxAcBuildOutcome {
    let total_bytes: usize = files.values().map(|s| s.len()).sum();
    if total_bytes > config::MAX_INPUT_BYTES {
        return oversized(total_bytes);
    }
    let Some(entry_src) = files.get(entry_path).cloned() else {
        return LinuxAcBuildOutcome::Error {
            code: "mn.worker.request".into(),
            message: format!("project entry path `{entry_path}` is not among the project files"),
        };
    };
    let snapshot = fnv1a64(entry_src.as_bytes());
    let compiled = match driver::compile_language_project(entry_path, files, caps) {
        Ok(c) => c,
        Err((failing_path, failing_src, failure)) => {
            return diagnosed(&failing_src, &failing_path, failure)
        }
    };
    let arm = compiled.arm();
    build_module_elf(
        target,
        compiled.checked(),
        &entry_src,
        entry_path,
        snapshot,
        entry,
        workdir,
        out_elf,
        text_lib_linux,
        collections_lib_linux,
        sched_lib_linux,
        &[],
        None,
        lang_nonce,
        arm,
    )
}

/// PLAN-1385: `build_direct_ac_linux_with_foreign` for an explicit checked
/// target. The request is settled before anything is compiled, emitted or
/// written: a target whose executable is not delivered is refused by name,
/// then every runtime library is admitted for that target's machine.
/// `TargetDesc::LINUX_X86_64` is the legacy door exactly.
#[allow(clippy::too_many_arguments)]
pub fn build_direct_ac_linux_for_target(
    target: TargetDesc,
    recipe: &str,
    src: &str,
    module_path: &str,
    entry: &str,
    caps: &[String],
    workdir: &Path,
    out_elf: &Path,
    text_lib_linux: &Path,
    collections_lib_linux: &Path,
    sched_lib_linux: Option<&Path>,
    foreign: Option<&ace_av::foreign_source::ForeignSpec>,
    extra_libs: &[std::path::PathBuf],
    lang_nonce: u64,
) -> LinuxAcBuildOutcome {
    let libs = [
        Some(text_lib_linux),
        Some(collections_lib_linux),
        sched_lib_linux,
    ]
    .into_iter()
    .flatten()
    .chain(extra_libs.iter().map(|p| p.as_path()));
    if let Err(err) = require_target_libraries(target, libs) {
        return LinuxAcBuildOutcome::Error {
            code: err.code(),
            message: err.message(),
        };
    }
    build_source(
        target,
        recipe,
        src,
        module_path,
        entry,
        caps,
        workdir,
        out_elf,
        text_lib_linux,
        collections_lib_linux,
        sched_lib_linux,
        foreign,
        extra_libs,
        lang_nonce,
    )
}

/// PLAN-1385: `build_direct_ac_linux_project_with_sched` for an explicit
/// checked target — the same up-front settlement as
/// [`build_direct_ac_linux_for_target`].
#[allow(clippy::too_many_arguments)]
pub fn build_direct_ac_linux_project_for_target(
    target: TargetDesc,
    entry_path: &str,
    files: std::collections::BTreeMap<String, String>,
    entry: &str,
    caps: &[String],
    workdir: &Path,
    out_elf: &Path,
    text_lib_linux: &Path,
    collections_lib_linux: &Path,
    sched_lib_linux: Option<&Path>,
    lang_nonce: u64,
) -> LinuxAcBuildOutcome {
    let libs = [
        Some(text_lib_linux),
        Some(collections_lib_linux),
        sched_lib_linux,
    ]
    .into_iter()
    .flatten();
    if let Err(err) = require_target_libraries(target, libs) {
        return LinuxAcBuildOutcome::Error {
            code: err.code(),
            message: err.message(),
        };
    }
    build_project(
        target,
        entry_path,
        files,
        entry,
        caps,
        workdir,
        out_elf,
        text_lib_linux,
        collections_lib_linux,
        sched_lib_linux,
        lang_nonce,
    )
}

/// The target gate shared by the PLAN-1385 doors: the Linux door first (an
/// identified-only target is refused by its capability and the Windows
/// target is refused outright, before any file is opened), then each
/// runtime library for the target's machine.
fn require_target_libraries<'a>(
    target: TargetDesc,
    libs: impl IntoIterator<Item = &'a Path>,
) -> Result<(), MnError> {
    target.require_linux_door()?;
    for lib in libs {
        target.require_runtime_library(lib)?;
    }
    Ok(())
}

/// Observation-only freestanding ARM64 entry. No user stderr, runtime
/// library or foreign environment shares the authenticated report channel.
/// Callers choose a fresh nonzero nonce independent of guest input.
pub fn build_aarch64_scalar_probe(
    module: &MirModule,
    workdir: &Path,
    nonce: u64,
) -> Result<link_driver::ElfLink, MnError> {
    if !module.is_host_console_profile() {
        return Err(MnError::Unsupported(
            "scalar",
            "expected host console MIR".into(),
        ));
    }
    let mut objects = Vec::new();
    let wrapper = emit_aarch64_scalar_objects(module, nonce, |unit| {
        objects.push(ObjectInput {
            name: unit.symbol,
            bytes: unit.bytes,
        });
        Ok(())
    })?;
    link_driver::link_aarch64_elf(&objects, &wrapper.bytes, workdir)
}

/// Stream reverified freestanding scalar objects to a bounded consumer.
/// No domain conversion: each split unit keeps its original MIR profile.
pub fn emit_aarch64_scalar_objects(
    module: &MirModule,
    nonce: u64,
    mut push: impl FnMut(emit::UnitObject) -> Result<(), MnError>,
) -> Result<emit::UnitObject, MnError> {
    let target = TargetDesc::LINUX_AARCH64;
    target.require_linux_door()?;
    verify_mir(module).map_err(|e| MnError::Admit("mir", format!("{e:?}")))?;
    let entry = module
        .funcs
        .get(module.entry as usize)
        .ok_or_else(|| MnError::Unsupported("scalar", "missing entry".into()))?;
    if nonce == 0
        || module.is_unit
        || !module.init.is_empty()
        || !module.globals.is_empty()
        || !module.host_imports.is_empty()
        || !module.sig_of(entry.sig).is_some_and(|s| {
            s.params.is_empty() && matches!(module.types.get(s.result as usize), Some(MirType::I32))
        })
        || module.funcs.iter().flat_map(|f| &f.slots).any(|s| {
            !matches!(
                module.types.get(s.ty as usize),
                Some(MirType::I32 | MirType::Bool)
            )
        })
    {
        return Err(MnError::Unsupported(
            "scalar",
            "ARM64 probe requires pure i32/bool code, () -> i32 and a nonzero nonce".into(),
        ));
    }
    let units = ace_av::cache::split_units(module)
        .map_err(|e| MnError::Backend(format!("scalar split: {e}")))?;
    for unit in &units {
        push(emit::emit_scalar_probe_elf(target, unit)?)?;
    }
    let shim = |name: &str, bytes| emit::UnitObject {
        symbol: name.into(),
        imports: Vec::new(),
        bytes,
    };
    push(shim(
        config::LINUX_START_TRAMPOLINE,
        linux_support::emit_linux_support_object_for(target)?,
    ))?;
    push(shim(
        "mn_typed_trap",
        console::emit_lang_trap_shim_elf_for(target, nonce)?,
    ))?;
    push(shim(
        console::LANG_EXIT_REPORT_SYMBOL,
        console::emit_lang_exit_shim_elf_for(target, nonce)?,
    ))?;
    let symbol = symbols::function_symbol(&module.owner, &entry.name);
    Ok(shim(
        config::START_SYMBOL,
        emit::emit_language_wrapper_for(target, &symbol, false, false, true)?,
    ))
}

/// PLAN-1501: stream checked AArch64 ELF objects for any admitted
/// `Mode::NativeObjects` closure (full scalar/wide-int/float/`fmod`/char/str/
/// record/stateful surface, plus reason-carrying trap shims for stateless runs).
/// Returns `(ac_start wrapper, needs_text_runtime)`.
pub fn emit_aarch64_native_objects(
    module: &MirModule,
    nonce: u64,
    mut push: impl FnMut(emit::UnitObject) -> Result<(), MnError>,
) -> Result<(emit::UnitObject, bool), MnError> {
    use cranelift_object::object::{File, Object, ObjectSymbol};

    let target = TargetDesc::LINUX_AARCH64;
    target.require_linux_door()?;
    verify_mir(module).map_err(|e| MnError::Admit("mir", format!("{e:?}")))?;
    let entry = module
        .funcs
        .get(module.entry as usize)
        .ok_or_else(|| MnError::Unsupported("scalar", "missing entry".into()))?;
    if nonce == 0 || module.is_unit || !module.host_imports.is_empty() {
        return Err(MnError::Unsupported(
            "scalar",
            "ARM64 native objects require a complete closure without host imports and a nonzero nonce"
                .into(),
        ));
    }
    if !module.sig_of(entry.sig).is_some_and(|s| {
        s.params.is_empty()
            && matches!(
                module.types.get(s.result as usize),
                Some(MirType::I32 | MirType::Bool | MirType::Char)
            )
    }) {
        return Err(MnError::Unsupported(
            "native-entry",
            "startup wrapper requires a zero-argument i32-family entry".into(),
        ));
    }
    let stateful = !module.globals.is_empty() || !module.init.is_empty();
    if stateful {
        emit::admit_program_startup(module)?;
    }
    let units = ace_av::cache::split_units(module)
        .map_err(|e| MnError::Backend(format!("scalar split: {e}")))?;
    let mut needs_text_runtime = module
        .capabilities
        .iter()
        .any(|cap| cap == ace_av_core::contract::TEXT_RUNTIME_CAPABILITY);
    for unit in &units {
        let obj = if stateful {
            emit::emit_program_unit_elf_for(target, unit)?
        } else {
            emit::emit_scalar_probe_elf(target, unit)?
        };
        if !needs_text_runtime {
            if let Ok(file) = File::parse(obj.bytes.as_slice()) {
                if file.symbols().any(|s| {
                    s.is_undefined()
                        && s.name().is_ok_and(|name| {
                            name.starts_with("ac_rt_") || matches!(name, "fmod" | "fmodf")
                        })
                }) {
                    needs_text_runtime = true;
                }
            }
        }
        push(obj)?;
    }
    let shim = |name: &str, bytes| emit::UnitObject {
        symbol: name.into(),
        imports: Vec::new(),
        bytes,
    };
    push(shim(
        config::LINUX_START_TRAMPOLINE,
        linux_support::emit_linux_support_object_for(target)?,
    ))?;
    if !stateful {
        push(shim(
            "mn_typed_trap",
            console::emit_lang_trap_shim_elf_for(target, nonce)?,
        ))?;
    }
    push(shim(
        console::LANG_EXIT_REPORT_SYMBOL,
        console::emit_lang_exit_shim_elf_for(target, nonce)?,
    ))?;
    let symbol = symbols::function_symbol(&module.owner, &entry.name);
    let wrapper_bytes = if stateful {
        emit::emit_program_wrapper_elf_for(target, module, false, true)?
    } else {
        emit::emit_language_wrapper_for(target, &symbol, false, false, true)?
    };
    Ok((
        shim(config::START_SYMBOL, wrapper_bytes),
        needs_text_runtime,
    ))
}

/// Stream checked AArch64 ELF objects for an admitted native-foreign closure.
/// Returns `(ac_start wrapper, needs_text_runtime)`.
pub fn emit_aarch64_foreign_objects(
    module: &MirModule,
    foreign: &ace_foreign_contract::manual::AdmittedForeign,
    nonce: u64,
    mut push: impl FnMut(emit::UnitObject) -> Result<(), MnError>,
) -> Result<(emit::UnitObject, bool), MnError> {
    use cranelift_object::object::{File, Object, ObjectSymbol};

    let target = TargetDesc::LINUX_AARCH64;
    target.require_linux_door()?;
    let entry = module
        .funcs
        .get(module.entry as usize)
        .ok_or_else(|| MnError::Unsupported("foreign", "missing entry".into()))?;
    if nonce == 0
        || module.is_unit
        || !module.init.is_empty()
        || !module.globals.is_empty()
        || !module.host_imports.is_empty()
        || !module.sig_of(entry.sig).is_some_and(|s| {
            s.params.is_empty()
                && matches!(
                    module.types.get(s.result as usize),
                    Some(MirType::I32 | MirType::Bool | MirType::Char)
                )
        })
    {
        return Err(MnError::Unsupported(
            "foreign",
            "ARM64 foreign emission requires a stateless () -> i32-family closure and nonzero nonce"
                .into(),
        ));
    }
    let units = ace_av::cache::split_units(module)
        .map_err(|e| MnError::Backend(format!("foreign split: {e}")))?;
    let mut needs_text_runtime = module
        .capabilities
        .iter()
        .any(|cap| cap == ace_av_core::contract::TEXT_RUNTIME_CAPABILITY);
    for unit in &units {
        let obj = emit::emit_arm_language_unit(unit, Some(foreign), None, false, true)?;
        if !needs_text_runtime {
            if let Ok(file) = File::parse(obj.bytes.as_slice()) {
                if file.symbols().any(|s| {
                    s.is_undefined() && s.name().is_ok_and(|name| name.starts_with("ac_rt_"))
                }) {
                    needs_text_runtime = true;
                }
            }
        }
        push(obj)?;
    }
    let shim = |name: &str, bytes| emit::UnitObject {
        symbol: name.into(),
        imports: Vec::new(),
        bytes,
    };
    push(shim(
        config::LINUX_START_TRAMPOLINE,
        linux_support::emit_linux_support_object_for(target)?,
    ))?;
    push(shim(
        "mn_typed_trap",
        console::emit_lang_trap_shim_elf_for(target, nonce)?,
    ))?;
    push(shim(
        console::LANG_EXIT_REPORT_SYMBOL,
        console::emit_lang_exit_shim_elf_for(target, nonce)?,
    ))?;
    let symbol = symbols::function_symbol(&module.owner, &entry.name);
    let wrapper = shim(
        config::START_SYMBOL,
        emit::emit_language_wrapper_for(target, &symbol, false, false, true)?,
    );
    Ok((wrapper, needs_text_runtime))
}

fn oversized(bytes: usize) -> LinuxAcBuildOutcome {
    LinuxAcBuildOutcome::Error {
        code: "mn.unsupported.input-size".into(),
        message: format!("source is {bytes} bytes, above the frozen input cap"),
    }
}

fn adapter_error(src: &str, path: &str, e: &ace_lowering::AdapterError) -> LinuxAcBuildOutcome {
    let msg = format!("{e:?}");
    LinuxAcBuildOutcome::Diagnosed {
        code: "mn.unsupported.adapter".into(),
        message: msg.clone(),
        source_error: Some(sd::source_diagnostic_for_adapter_error(src, path, msg)),
    }
}

fn diagnosed(src: &str, path: &str, failure: sd::CompileFailure) -> LinuxAcBuildOutcome {
    let err = sd::mn_error_from_compile_failure(src, path, failure, sd::Operation::cold(src));
    LinuxAcBuildOutcome::Diagnosed {
        code: err.code().to_string(),
        message: err.message().to_string(),
        source_error: err.source_diagnostic().cloned(),
    }
}

#[allow(clippy::too_many_arguments)]
fn build_module_elf(
    target: TargetDesc,
    checked: &ace_core::verify::CheckedModule,
    src: &str,
    path: &str,
    snapshot: u64,
    entry: &str,
    workdir: &Path,
    out_elf: &Path,
    text_lib_linux: &Path,
    collections_lib_linux: &Path,
    sched_lib_linux: Option<&Path>,
    extra_libs: &[std::path::PathBuf],
    foreign_env: Option<&ace_foreign_contract::manual::AdmittedForeign>,
    lang_nonce: u64,
    arm: driver::Arm,
) -> LinuxAcBuildOutcome {
    // Mirror the Windows `build_arm` dispatch and role-based language entry
    // selection.  The source front door's domain (Scalar/Core/Data/Owned/
    // Numeric/Aggregates/LanguageAuto) already chose the arm; the Linux
    // builder must not flatten every non-Owned source into the language arm.
    let entry = driver::effective_language_entry(arm, checked, entry);
    let lowered = match arm {
        driver::Arm::Scalar => ace_lowering::lower_checked(checked, entry, snapshot),
        driver::Arm::Data => ace_lowering::lower_checked_data(checked, entry, snapshot),
        driver::Arm::Owned => ace_lowering::lower_checked_owned(checked, entry, snapshot),
        driver::Arm::Numeric => ace_lowering::lower_checked_closures(checked, entry, snapshot),
        driver::Arm::Language => {
            ace_lowering::lower_checked_auto_language(checked, entry, snapshot)
        }
    };
    let module = match lowered {
        Ok(m) => m,
        Err(e) => return adapter_error(src, path, &e),
    };
    if let Err(MirVerifyError::Invalid {
        code,
        message,
        span,
    }) = verify_mir(&module)
    {
        if let MnError::Source(snap) = sd::mn_error_from_mir_verify(
            src,
            path,
            &code,
            message,
            span.map(|s| (s.start as usize, s.end as usize)),
            sd::Operation::cold(src),
        ) {
            let primary = snap.causes.get(snap.primary);
            return LinuxAcBuildOutcome::Diagnosed {
                code: primary.map(|c| c.code.clone()).unwrap_or(code),
                message: primary.map(|c| c.message.clone()).unwrap_or_default(),
                source_error: Some(*snap),
            };
        }
    }
    // The same routes the Windows language arm picks (`driver.rs` `run_arm`):
    // closures, collections/dynamic-value (excluding scheduler+error modules),
    // and generic/scheduler.
    let nonce = lang_nonce;
    let sched_lane_module = crate::sched::module_has_sched_instructions(&module)
        && collections_lower::module_has_error_edges(&module);
    let res = if driver::closures::module_has_closure_instructions(&module) {
        build_closures_elf(
            target,
            checked,
            snapshot,
            entry,
            workdir,
            out_elf,
            collections_lib_linux,
            nonce,
        )
        .map(|(lang_err, link)| ("closures", lang_err, link))
    } else if foreign_env.is_none()
        && !sched_lane_module
        && (collections::module_has_collections_instructions(&module)
            || collections::module_has_dynamic_value_face(&module))
    {
        build_collections_elf(
            target,
            &module,
            entry,
            workdir,
            out_elf,
            collections_lib_linux,
            nonce,
        )
        .map(|(lang_err, link)| ("collections", lang_err, link))
    } else {
        build_generic_elf(
            target,
            &module,
            entry,
            workdir,
            out_elf,
            text_lib_linux,
            Some(collections_lib_linux),
            sched_lib_linux,
            extra_libs,
            foreign_env,
            nonce,
            arm == driver::Arm::Scalar && nonce != 0,
        )
    };
    match res {
        Ok((arm, lang_error, link)) => LinuxAcBuildOutcome::Ready {
            link,
            arm: arm.to_string(),
            elf_path: out_elf.display().to_string(),
            lang_error,
            lang_nonce_hex: format!("{lang_nonce:016x}"),
            target: target.triple().to_string(),
            abi: target.abi_tag().to_string(),
        },
        Err(MnError::MirVerify {
            code,
            message,
            span,
        }) => match sd::mn_error_from_mir_verify(
            src,
            path,
            &code,
            message,
            span,
            sd::Operation::cold(src),
        ) {
            MnError::Source(snap) => {
                let primary = snap.causes.get(snap.primary);
                LinuxAcBuildOutcome::Diagnosed {
                    code: primary.map(|c| c.code.clone()).unwrap_or(code),
                    message: primary.map(|c| c.message.clone()).unwrap_or_default(),
                    source_error: Some(*snap),
                }
            }
            other => LinuxAcBuildOutcome::Error {
                code: other.code().to_string(),
                message: other.message().to_string(),
            },
        },
        Err(MnError::Source(snap)) => {
            let primary = snap.causes.get(snap.primary);
            LinuxAcBuildOutcome::Diagnosed {
                code: primary
                    .map(|c| c.code.clone())
                    .unwrap_or_else(|| "mn.source".into()),
                message: primary.map(|c| c.message.clone()).unwrap_or_default(),
                source_error: Some(*snap),
            }
        }
        Err(MnError::Unsupported(kind, message)) if kind == "capture" => {
            // Native closure-capture admission is a real source-language
            // refusal on Windows (default typecheck stage), not a build
            // failure.  Preserve the original code/message and bind the
            // structured cause to this exact source; all other Unsupported
            // errors and normal build/link failures remain Error outcomes.
            let code = format!("mn.unsupported.{kind}");
            let source_error = Some(sd::source_diagnostic_for_unsupported_capture(
                src,
                path,
                message.clone(),
            ));
            LinuxAcBuildOutcome::Diagnosed {
                code,
                message,
                source_error,
            }
        }
        Err(err) => LinuxAcBuildOutcome::Error {
            code: err.code().to_string(),
            message: err.message().to_string(),
        },
    }
}

/// PLAN-1251: the closures route of the ordinary language arm — the twin of
/// the Windows `run_arm` closures branch (`units_from_checked_with_platform`
/// with `is_language`, linked through the collections runtime). The same ELF
/// unit/wrapper emitters the PLAN-1063 stdlib builder already uses on Linux.
fn build_closures_elf(
    target: TargetDesc,
    checked: &ace_core::verify::CheckedModule,
    snapshot: u64,
    entry: &str,
    workdir: &Path,
    out_elf: &Path,
    collections_lib_linux: &Path,
    lang_nonce: u64,
) -> Result<(bool, Option<link_driver::ElfLink>), MnError> {
    let caps = ace_lowering::hir_adapter::base_capabilities(checked);
    let units = driver::closures::units_from_checked_with_platform(
        checked, snapshot, &caps, true, false, entry,
    )?;
    let entry_meta = driver::closures::check_closures_interfaces(&units, entry, true, true, false)?;
    let lang_err = units.iter().any(collections_lower::module_has_error_edges);
    if lang_err {
        console::admit_lang_error_channel(
            units
                .iter()
                .flat_map(|u| u.host_imports.iter().map(|h| h.symbol.as_str())),
        )?;
    }
    let lang_nonce = if lang_nonce != 0
        && console::admit_lang_error_channel(
            units
                .iter()
                .flat_map(|u| u.host_imports.iter().map(|h| h.symbol.as_str())),
        )
        .is_ok()
    {
        lang_nonce
    } else {
        0
    };
    let mut objects = Vec::with_capacity(units.len() + 3);
    for (i, unit) in units.iter().enumerate() {
        let obj = crate::closures_lower::emit_unit_elf_for(target, unit, lang_err, false)?;
        objects.push(ObjectInput {
            name: format!("mn-closures-unit-{i}"),
            bytes: obj.bytes,
        });
    }
    objects.push(ObjectInput {
        name: "mn-linux-support".into(),
        bytes: linux_support::emit_linux_support_object_for(target)?,
    });
    if lang_err {
        objects.push(ObjectInput {
            name: "mn-lang-error-shim-elf".into(),
            bytes: console::emit_lang_error_shim_elf_for(target, false, lang_nonce)?,
        });
    }
    let report_wide_exit = lang_nonce != 0;
    if report_wide_exit {
        objects.push(ObjectInput {
            name: "mn-lang-exit-shim-elf".into(),
            bytes: console::emit_lang_exit_shim_elf_for(target, lang_nonce)?,
        });
    }
    let knobs = WrapperKnobs {
        lang_error: lang_err,
        lang_nonce,
        #[cfg(all(test, target_os = "linux", target_arch = "aarch64"))]
        observe: spark_1338::probe() == Some(true),
        ..WrapperKnobs::default()
    };
    let wrapper = collections_lower::emit_wrapper_impl(
        &entry_meta.symbol,
        &knobs,
        None,
        &[],
        0,
        ExitMode::Cell,
        target,
        report_wide_exit,
    )?;
    if target == TargetDesc::LINUX_AARCH64 {
        let link = link_driver::link_arm(
            &objects,
            &wrapper,
            workdir,
            link_driver::ArmRuntime::Language {
                archive: collections_lib_linux,
                output: out_elf,
                extra_libs: &[],
                allow_multiple_definition: false,
            },
        )?;
        return Ok((lang_err, Some(link)));
    }
    let linked = link_driver::link_elf_with_libs(
        &objects,
        &wrapper,
        MnOsTarget::LinuxGnu.link_entry(),
        workdir,
        &[collections_lib_linux.to_path_buf()],
        "plan1251-linux-language-closures",
    )?;
    publish_and_audit(&linked.exe_path, out_elf)?;
    Ok((lang_err, None))
}

#[allow(clippy::too_many_arguments)]
fn build_generic_elf(
    target: TargetDesc,
    module: &MirModule,
    entry: &str,
    workdir: &Path,
    out_elf: &Path,
    text_lib_linux: &Path,
    collections_lib_linux: Option<&Path>,
    sched_lib_linux: Option<&Path>,
    extra_libs: &[std::path::PathBuf],
    foreign_env: Option<&ace_foreign_contract::manual::AdmittedForeign>,
    lang_nonce: u64,
    scalar_trap_probe: bool,
) -> Result<(&'static str, bool, Option<link_driver::ElfLink>), MnError> {
    let checked_mir = verify_mir(module).map_err(|e| {
        let code = match &e {
            MirVerifyError::Unsupported { code, .. } => format!("mir.{code}"),
            MirVerifyError::Invalid { code, .. } => format!("mir.{code}"),
            MirVerifyError::Resource { kind, .. } => kind.code().to_string(),
        };
        MnError::Unsupported("mir", format!("{code}: {e:?}"))
    })?;
    let sched_lane = crate::sched::module_has_sched_instructions(checked_mir.module());
    let sched_ctx = if sched_lane {
        Some(
            crate::sched::sched_callees_for_desc(checked_mir.module(), true, target).map_err(
                |d| MnError::Unsupported("sched.value", format!("{}: {}", d.code, d.message)),
            )?,
        )
    } else {
        None
    };
    let units = ace_av::cache::split_units(checked_mir.module())
        .map_err(|e| MnError::Backend(format!("unit split: {e}")))?;
    let lang_err = collections_lower::module_has_error_edges(checked_mir.module());
    if lang_err || sched_lane {
        console::admit_lang_error_channel(
            checked_mir
                .module()
                .host_imports
                .iter()
                .map(|h| h.symbol.as_str()),
        )?;
    }
    let mut objects = Vec::with_capacity(units.len() + 4);
    for (i, unit) in units.iter().enumerate() {
        let obj = if target == TargetDesc::LINUX_AARCH64 {
            emit::emit_arm_language_unit(
                unit,
                foreign_env,
                sched_ctx.as_ref(),
                lang_err,
                scalar_trap_probe,
            )?
        } else if scalar_trap_probe {
            emit::emit_language_foreign_unit_elf_trap_probe_with(unit, foreign_env, lang_err)?
        } else {
            match &sched_ctx {
                Some(ctx) => emit::emit_language_sched_unit_elf_with(unit, ctx, lang_err)?,
                None => emit::emit_language_foreign_unit_elf_with(unit, foreign_env, lang_err)?,
            }
        };
        objects.push(ObjectInput {
            name: format!("mn-lang-unit-{i}"),
            bytes: obj.bytes,
        });
    }
    objects.push(ObjectInput {
        name: "mn-linux-support".into(),
        bytes: linux_support::emit_linux_support_object_for(target)?,
    });
    if scalar_trap_probe {
        objects.push(ObjectInput {
            name: "mn-lang-trap-shim-elf".into(),
            bytes: console::emit_lang_trap_shim_elf_for(target, lang_nonce)?,
        });
    }
    let uses_host = checked_mir.module().funcs.iter().any(|f| {
        f.blocks.iter().any(|b| {
            b.instrs
                .iter()
                .any(|i| matches!(i, MirInstr::HostCall { .. }))
        })
    });
    if uses_host {
        objects.push(ObjectInput {
            name: "mn-console-shim-elf".into(),
            bytes: console::emit_console_shim_elf_for(target)?,
        });
    }
    let uses_platform = checked_mir.module().funcs.iter().any(|f| {
        f.blocks.iter().any(|b| {
            b.instrs
                .iter()
                .any(|i| matches!(i, MirInstr::PlatformCall { .. }))
        })
    });
    if uses_platform {
        objects.push(ObjectInput {
            name: "mn-platform-shim-elf".into(),
            bytes: platform_io_linux::emit_platform_shim_elf_for(target, false)?,
        });
    }
    if lang_err {
        objects.push(ObjectInput {
            name: "mn-lang-error-shim-elf".into(),
            bytes: console::emit_lang_error_shim_elf_for(target, sched_lane, lang_nonce)?,
        });
    }
    let entry_unit = units
        .iter()
        .find(|u| u.funcs[0].name == entry)
        .ok_or_else(|| {
            MnError::Unsupported(
                "entry",
                format!("entry unit `{entry}` not among split units"),
            )
        })?;
    let sig = entry_unit.sig_of(entry_unit.funcs[0].sig).ok_or_else(|| {
        MnError::Unsupported("entry", format!("entry `{entry}` has no signature"))
    })?;
    let mut unit_entry = false;
    let result_ok = match entry_unit.types.get(sig.result as usize) {
        Some(MirType::I32) | Some(MirType::Bool) | Some(MirType::Char) => true,
        Some(MirType::Unit) => {
            unit_entry = true;
            true
        }
        _ => false,
    };
    if !sig.params.is_empty() || !result_ok {
        return Err(MnError::Unsupported(
            "entry",
            "entry must be zero-param with an i32-family or unit result".into(),
        ));
    }
    let report_wide_exit = lang_nonce != 0 && !unit_entry;
    if report_wide_exit {
        objects.push(ObjectInput {
            name: "mn-lang-exit-shim-elf".into(),
            bytes: console::emit_lang_exit_shim_elf_for(target, lang_nonce)?,
        });
    }
    let entry_symbol = symbols::function_symbol(&checked_mir.module().owner, entry);
    let wrapper = if sched_lane {
        crate::sched::emit_wrapper(
            &entry_symbol,
            target,
            uses_platform,
            true,
            unit_entry,
            lang_err,
            lang_nonce,
            report_wide_exit,
        )?
    } else {
        emit::emit_language_wrapper_for(
            target,
            &entry_symbol,
            unit_entry,
            lang_err,
            report_wide_exit,
        )?
    };
    let async_foreign = foreign_env.is_some_and(|env| {
        env.source_declarations_ref()
            .iter()
            .any(|d| d.resource().is_some_and(|r| r.async_completion))
    });
    let objects_need_coll_rt = std::iter::once(wrapper.as_slice())
        .chain(objects.iter().map(|o| o.bytes.as_slice()))
        .any(|bytes| {
            use cranelift_object::object::{File, Object, ObjectSymbol};
            File::parse(bytes).is_ok_and(|file| {
                file.symbols().any(|sym| {
                    sym.is_undefined()
                        && sym.name().is_ok_and(|name| {
                            name.starts_with("mn_coll_")
                                || name.starts_with("ace_async_port_")
                                || name.starts_with("ace_foreign_")
                        })
                })
            })
        });
    let needs_coll_rt = !sched_lane
        && (collections::module_has_collections_instructions(checked_mir.module())
            || async_foreign
            || foreign_env.is_some_and(|env| {
                env.source_declarations_ref().iter().any(|d| {
                    d.resource().is_some_and(|r| {
                        r.owned_bytes
                            || r.typed_slices
                            || r.structured_error.is_some()
                            || r.typed_handles
                            || r.repr_c
                    })
                })
            })
            || objects_need_coll_rt);
    let support_lib = if sched_lane {
        sched_lib_linux
            .ok_or_else(|| MnError::Infra("missing prepared Linux scheduler runtime".into()))?
            .to_path_buf()
    } else if needs_coll_rt {
        collections_lib_linux
            .ok_or_else(|| MnError::Infra("missing prepared Linux collections runtime".into()))?
            .to_path_buf()
    } else {
        text_lib_linux.to_path_buf()
    };
    let lane = if sched_lane {
        "sched"
    } else if async_foreign {
        "async"
    } else {
        "generic"
    };
    if target == TargetDesc::LINUX_AARCH64 {
        let link = link_driver::link_arm(
            &objects,
            &wrapper,
            workdir,
            link_driver::ArmRuntime::Language {
                archive: &support_lib,
                output: out_elf,
                extra_libs,
                allow_multiple_definition: foreign_env.is_some(),
            },
        )?;
        return Ok((lane, lang_err, Some(link)));
    }
    let mut libs = vec![support_lib];
    libs.extend(extra_libs.iter().cloned());
    let linked = link_driver::link_elf_with_libs_opts(
        &objects,
        &wrapper,
        MnOsTarget::LinuxGnu.link_entry(),
        workdir,
        &libs,
        if sched_lane {
            "plan1267-linux-language-sched"
        } else {
            "plan1181-linux-language-generic"
        },
        foreign_env.is_some(),
    )?;
    publish_and_audit(&linked.exe_path, out_elf)?;
    Ok((lane, lang_err, None))
}

fn build_collections_elf(
    target: TargetDesc,
    module: &MirModule,
    entry: &str,
    workdir: &Path,
    out_elf: &Path,
    collections_lib_linux: &Path,
    lang_nonce: u64,
) -> Result<(bool, Option<link_driver::ElfLink>), MnError> {
    let units = ace_av::cache::split_units(module)
        .map_err(|e| MnError::Backend(format!("unit split: {e}")))?;
    let entry_unit = units
        .iter()
        .find(|u| u.funcs[0].name == entry)
        .ok_or_else(|| {
            MnError::Unsupported(
                "entry",
                format!("entry unit `{entry}` not among split units"),
            )
        })?;
    let sig = entry_unit.sig_of(entry_unit.funcs[0].sig).ok_or_else(|| {
        MnError::Unsupported("entry", format!("entry `{entry}` has no signature"))
    })?;
    // PLAN-1251: mirror the Windows language lane (`collections_driver.rs`
    // `use_lang_nonce`). A language-lane nonce lets the collections runtime
    // report an authenticated runtime trap (`MN-LANG-TRAP <nonce> …`) and
    // lets a Dyn entry publish Str/List/Object result frames through
    // `DynAuto`; without it a trap is only the bare exit 70.
    let lang_nonce_active = lang_nonce != 0
        && console::admit_lang_error_channel(
            units
                .iter()
                .flat_map(|u| u.host_imports.iter().map(|h| h.symbol.as_str())),
        )
        .is_ok();
    let lang_nonce = if lang_nonce_active { lang_nonce } else { 0 };
    let exit_mode = match entry_unit.types.get(sig.result as usize) {
        Some(MirType::Dyn) if lang_nonce_active => ExitMode::DynAuto,
        Some(MirType::Dyn) => {
            let layouts = crate::collections_layout::descriptors(entry_unit)?;
            let idx = entry_unit
                .types
                .iter()
                .position(|t| matches!(t, MirType::I32))
                .ok_or_else(|| {
                    MnError::Unsupported("entry", "Dyn entry has no i32 descriptor".into())
                })?;
            ExitMode::DynI32(layouts[idx].words())
        }
        Some(MirType::I32 | MirType::Bool | MirType::Char | MirType::Unit) => ExitMode::Cell,
        _ => {
            return Err(MnError::Unsupported(
                "entry",
                "collections entry must return i32-family, unit, or Dyn".into(),
            ));
        }
    };
    let lang_err = units.iter().any(collections_lower::module_has_error_edges);
    if lang_err {
        console::admit_lang_error_channel(
            units
                .iter()
                .flat_map(|u| u.host_imports.iter().map(|h| h.symbol.as_str())),
        )?;
    }
    let mut objects = Vec::with_capacity(units.len() + 3);
    for (i, unit) in units.iter().enumerate() {
        let obj = collections_lower::emit_unit_elf_for(target, unit, lang_err)?;
        objects.push(ObjectInput {
            name: format!("mn-coll-unit-{i}"),
            bytes: obj.bytes,
        });
    }
    objects.push(ObjectInput {
        name: "mn-linux-support".into(),
        bytes: linux_support::emit_linux_support_object_for(target)?,
    });
    if lang_err {
        objects.push(ObjectInput {
            name: "mn-lang-error-shim-elf".into(),
            bytes: console::emit_lang_error_shim_elf_for(target, false, lang_nonce)?,
        });
    }
    let report_wide_exit =
        lang_nonce != 0 && matches!(exit_mode, ExitMode::Cell | ExitMode::DynI32(_));
    if report_wide_exit {
        objects.push(ObjectInput {
            name: "mn-lang-exit-shim-elf".into(),
            bytes: console::emit_lang_exit_shim_elf_for(target, lang_nonce)?,
        });
    }
    let entry_symbol = symbols::function_symbol(&entry_unit.owner, entry);
    let knobs = WrapperKnobs {
        lang_error: lang_err,
        lang_nonce,
        #[cfg(all(test, target_os = "linux", target_arch = "aarch64"))]
        observe: spark_1338::probe() == Some(true),
        ..WrapperKnobs::default()
    };
    let wrapper = collections_lower::emit_wrapper_impl(
        &entry_symbol,
        &knobs,
        None,
        &[],
        0,
        exit_mode,
        target,
        report_wide_exit,
    )?;
    if target == TargetDesc::LINUX_AARCH64 {
        let link = link_driver::link_arm(
            &objects,
            &wrapper,
            workdir,
            link_driver::ArmRuntime::Language {
                archive: collections_lib_linux,
                output: out_elf,
                extra_libs: &[],
                allow_multiple_definition: false,
            },
        )?;
        return Ok((lang_err, Some(link)));
    }
    let linked = link_driver::link_elf_with_libs(
        &objects,
        &wrapper,
        MnOsTarget::LinuxGnu.link_entry(),
        workdir,
        &[collections_lib_linux.to_path_buf()],
        "plan1181-linux-language-collections",
    )?;
    publish_and_audit(&linked.exe_path, out_elf)?;
    Ok((lang_err, None))
}

/// The post-link gate: the actual file is audited (ELF64 x86-64 ET_EXEC, no
/// interpreter, no dynamic segment, no undefined symbol) before it replaces
/// `out_elf` — a request's or a manifest's declared target never overrides
/// what the bytes are.
pub(crate) fn publish_and_audit(built_elf: &Path, out_elf: &Path) -> Result<(), MnError> {
    let bytes = std::fs::read(built_elf)
        .map_err(|e| MnError::Infra(format!("read built elf {}: {e}", built_elf.display())))?;
    let report = platform_io_linux::audit_elf_dependencies(&bytes)?;
    if !report.elf64_x86_64_exec
        || report.interpreter.is_some()
        || report.has_dynamic
        || !report.undefined_symbols.is_empty()
    {
        return Err(MnError::Infra(format!(
            "ELF dependency audit failed: exec={} interp={:?} dynamic={} undef={:?}",
            report.elf64_x86_64_exec,
            report.interpreter,
            report.has_dynamic,
            report.undefined_symbols
        )));
    }
    if let Some(parent) = out_elf.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| MnError::Infra(format!("create {}: {e}", parent.display())))?;
    }
    std::fs::write(out_elf, &bytes)
        .map_err(|e| MnError::Infra(format!("write {}: {e}", out_elf.display())))?;
    Ok(())
}

/// PLAN-1063: build a static Linux x86-64 ELF64 executable for a checked
/// stdlib package (`Closures`/`Aggregates`/`Language` domain) with capability
/// authorization, closures/platform lowering, SystemV ELF unit emission, and
/// dependency auditing.
#[allow(clippy::too_many_arguments)]
pub fn build_stdlib_ac_linux(
    checked: &ace_core::verify::CheckedModule,
    entry: &str,
    caps: &[String],
    workdir: &Path,
    out_elf: &Path,
    collections_lib_linux: &Path,
    snapshot: u64,
    lang_nonce: u64,
) -> LinuxAcBuildOutcome {
    // Preserve the implicit x86 entry's original source/authorization diagnostic
    // order. Explicit targets always validate the archive before lowering.
    build_stdlib_product_traced(
        TargetDesc::LINUX_X86_64,
        checked,
        entry,
        caps,
        workdir,
        out_elf,
        collections_lib_linux,
        snapshot,
        lang_nonce,
        &mut DirectAcTrace::default(),
        None,
        false,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn build_stdlib_ac_linux_for_target(
    target: TargetDesc,
    checked: &ace_core::verify::CheckedModule,
    entry: &str,
    caps: &[String],
    workdir: &Path,
    out_elf: &Path,
    collections_lib_linux: &Path,
    snapshot: u64,
    lang_nonce: u64,
) -> LinuxAcBuildOutcome {
    let mut trace = DirectAcTrace::default();
    build_stdlib_ac_linux_for_target_traced(
        target,
        checked,
        entry,
        caps,
        workdir,
        out_elf,
        collections_lib_linux,
        snapshot,
        lang_nonce,
        &mut trace,
    )
}

/// PLAN-1448: [`build_stdlib_ac_linux_for_target`] plus a staged trace. The
/// target/runtime gates run before lowering and record their own stage.
/// PLAN-1497: build a Spark Linux AArch64 stdlib/boot executable with
/// authenticated wide-exit (`MN-LANG-EXIT`) reporting enabled when
/// `lang_nonce != 0` so full 32-bit boot reduction codes survive Linux's 8-bit
/// waitpid status channel.
#[allow(clippy::too_many_arguments)]
pub fn build_stdlib_ac_linux_for_target_wide_exit(
    target: TargetDesc,
    checked: &ace_core::verify::CheckedModule,
    entry: &str,
    caps: &[String],
    workdir: &Path,
    out_elf: &Path,
    collections_lib_linux: &Path,
    snapshot: u64,
    lang_nonce: u64,
) -> LinuxAcBuildOutcome {
    let mut trace = DirectAcTrace::default();
    build_stdlib_explicit(
        target,
        checked,
        entry,
        caps,
        workdir,
        out_elf,
        collections_lib_linux,
        snapshot,
        lang_nonce,
        &mut trace,
        None,
        lang_nonce != 0,
    )
}

#[allow(clippy::too_many_arguments)]
pub fn build_stdlib_ac_linux_for_target_traced(
    target: TargetDesc,
    checked: &ace_core::verify::CheckedModule,
    entry: &str,
    caps: &[String],
    workdir: &Path,
    out_elf: &Path,
    collections_lib_linux: &Path,
    snapshot: u64,
    lang_nonce: u64,
    trace: &mut DirectAcTrace,
) -> LinuxAcBuildOutcome {
    build_stdlib_explicit(
        target,
        checked,
        entry,
        caps,
        workdir,
        out_elf,
        collections_lib_linux,
        snapshot,
        lang_nonce,
        trace,
        None,
        false,
    )
}

/// Emit only the admitted Gen1 function objects with this frozen Spark
/// configuration. Platform support, shims and the startup wrapper retain
/// their existing configuration.
#[allow(clippy::too_many_arguments)]
pub fn build_stdlib_ac_linux_for_target_configured(
    target: TargetDesc,
    checked: &ace_core::verify::CheckedModule,
    entry: &str,
    caps: &[String],
    workdir: &Path,
    out_elf: &Path,
    collections_lib_linux: &Path,
    snapshot: u64,
    lang_nonce: u64,
    trace: &mut DirectAcTrace,
    config: &gen1_codegen::Config,
) -> LinuxAcBuildOutcome {
    build_stdlib_explicit(
        target,
        checked,
        entry,
        caps,
        workdir,
        out_elf,
        collections_lib_linux,
        snapshot,
        lang_nonce,
        trace,
        Some(config),
        false,
    )
}

#[allow(clippy::too_many_arguments)]
fn build_stdlib_explicit(
    target: TargetDesc,
    checked: &ace_core::verify::CheckedModule,
    entry: &str,
    caps: &[String],
    workdir: &Path,
    out_elf: &Path,
    collections_lib_linux: &Path,
    snapshot: u64,
    lang_nonce: u64,
    trace: &mut DirectAcTrace,
    config: Option<&gen1_codegen::Config>,
    report_wide_exit: bool,
) -> LinuxAcBuildOutcome {
    *trace = DirectAcTrace::default();
    trace.requested_caps = caps.to_vec();
    trace.last_stage = "target_gate".into();
    if config.is_some() && target != TargetDesc::LINUX_AARCH64 {
        trace.last_stage = "target_gate_rejected".into();
        return LinuxAcBuildOutcome::Error {
            code: "mn.unsupported.target".into(),
            message: format!(
                "Gen1 function ISA requires Linux AArch64, got {}",
                target.triple()
            ),
        };
    }
    if let Err(e) = require_target_libraries(target, [collections_lib_linux]) {
        trace.last_stage = "target_gate_rejected".into();
        return LinuxAcBuildOutcome::Error {
            code: e.code(),
            message: e.message(),
        };
    }
    build_stdlib_product_traced(
        target,
        checked,
        entry,
        caps,
        workdir,
        out_elf,
        collections_lib_linux,
        snapshot,
        lang_nonce,
        trace,
        config,
        report_wide_exit,
    )
}

#[allow(clippy::too_many_arguments)]
fn build_stdlib_product_traced(
    target: TargetDesc,
    checked: &ace_core::verify::CheckedModule,
    entry: &str,
    caps: &[String],
    workdir: &Path,
    out_elf: &Path,
    collections_lib_linux: &Path,
    snapshot: u64,
    lang_nonce: u64,
    trace: &mut DirectAcTrace,
    config: Option<&gen1_codegen::Config>,
    report_wide_exit: bool,
) -> LinuxAcBuildOutcome {
    match detail::build(target == TargetDesc::LINUX_AARCH64, || {
        build_stdlib_ac_linux_inner(
            target,
            checked,
            entry,
            caps,
            workdir,
            out_elf,
            collections_lib_linux,
            snapshot,
            lang_nonce,
            trace,
            config,
            report_wide_exit,
        )
    }) {
        Ok((lang_error, link)) => {
            trace.last_stage = "ready".into();
            LinuxAcBuildOutcome::Ready {
                link,
                arm: "closures-platform-linux".into(),
                elf_path: out_elf.display().to_string(),
                lang_error,
                lang_nonce_hex: format!("{lang_nonce:016x}"),
                target: target.triple().to_string(),
                abi: target.abi_tag().to_string(),
            }
        }
        Err(err) => LinuxAcBuildOutcome::Error {
            code: err.code().to_string(),
            message: err.message().to_string(),
        },
    }
}

#[allow(clippy::too_many_arguments)]
fn build_stdlib_ac_linux_inner(
    target: TargetDesc,
    checked: &ace_core::verify::CheckedModule,
    entry: &str,
    caps: &[String],
    workdir: &Path,
    out_elf: &Path,
    collections_lib_linux: &Path,
    snapshot: u64,
    lang_nonce: u64,
    trace: &mut DirectAcTrace,
    config: Option<&gen1_codegen::Config>,
    report_wide_exit: bool,
) -> Result<(bool, Option<link_driver::ElfLink>), MnError> {
    let is_language = false;
    trace.last_stage = "lowering".into();
    let phase = detail::stage("lowering");
    let t = std::time::Instant::now();
    let lowered = ace_lowering::lower_checked_closures(checked, entry, snapshot);
    trace.lowering_ms = t.elapsed().as_millis() as u64;
    drop(phase);
    let mut module = lowered.map_err(|e| MnError::Unsupported("adapter", format!("{e:?}")))?;

    trace.last_stage = "authorize".into();
    let phase = detail::stage("authorize");
    let t = std::time::Instant::now();
    let authorized = driver::authorize_reachable_platform_imports(&module, entry, caps);
    trace.authorize_ms = t.elapsed().as_millis() as u64;
    drop(phase);
    let granted_caps = authorized?;
    detail::module(&module);
    trace.granted_caps = granted_caps.clone();
    trace.host_imports = module
        .host_imports
        .iter()
        .map(|h| h.symbol.clone())
        .collect();
    for cap in &granted_caps {
        if !module.capabilities.iter().any(|c| c == cap) {
            module.capabilities.push(cap.clone());
        }
    }
    let platform_route = !module.host_imports.is_empty();
    let mut unit_caps = ace_lowering::hir_adapter::base_capabilities(checked);
    unit_caps.extend(granted_caps.iter().cloned());

    trace.last_stage = "units_admit".into();
    let phase = detail::stage("units_admit");
    let t = std::time::Instant::now();
    let units_result: Result<_, MnError> = (|| {
        let raw_units = crate::driver::closures::units_from_checked_with_platform(
            checked,
            snapshot,
            &unit_caps,
            is_language,
            platform_route,
            entry,
        )?;
        let units = if platform_route {
            crate::driver::closures::prune_units(&raw_units, entry)
        } else {
            raw_units
        };
        let entry_meta = crate::driver::closures::check_closures_interfaces(
            &units,
            entry,
            is_language,
            true,
            platform_route,
        )?;
        Ok((units, entry_meta))
    })();
    trace.units_admit_ms = t.elapsed().as_millis() as u64;
    drop(phase);
    let (units, entry_meta) = units_result?;
    let lang_err = is_language
        && units
            .iter()
            .any(|u| crate::collections_lower::module_has_error_edges(u));
    if lang_err {
        console::admit_lang_error_channel(
            units
                .iter()
                .flat_map(|u| u.host_imports.iter().map(|h| h.symbol.as_str())),
        )?;
    }
    trace.unit_count = units.len();
    trace.last_stage = "emit".into();
    let phase = detail::stage("emit");
    let t = std::time::Instant::now();
    let emit_result: Result<(Vec<ObjectInput>, Vec<u8>), MnError> = (|| {
        let mut objects = Vec::with_capacity(units.len() + 3);
        let mut audit = config.map(gen1_codegen::Audit::new);
        for (i, unit) in units.iter().enumerate() {
            detail::begin_function(i, unit);
            let label = unit.funcs.first().map(|f| f.name.as_str()).unwrap_or("?");
            let emitted = crate::closures_lower::emit_unit_elf_audited(
                target,
                unit,
                lang_err,
                platform_route,
                audit.as_mut(),
            );
            let obj = emitted.map_err(|err| match err {
                MnError::Unsupported(k, m) => {
                    MnError::Unsupported(k, format!("unit `{label}`: {m}"))
                }
                MnError::Admit(k, m) => MnError::Admit(k, format!("unit `{label}`: {m}")),
                MnError::Backend(m) => MnError::Backend(format!("unit `{label}`: {m}")),
                MnError::Resource(k, m) => MnError::Resource(k, format!("unit `{label}`: {m}")),
                MnError::Infra(m) => MnError::Infra(format!("unit `{label}`: {m}")),
                other => other,
            })?;
            detail::end_function(&obj);
            objects.push(ObjectInput {
                name: format!("mn-closures-unit-{i}"),
                bytes: obj.bytes,
            });
        }
        if let Some(audit) = audit {
            trace.isa_readback = Some(audit.finish(units.len())?);
        }
        let support = detail::stage("support");
        objects.push(ObjectInput {
            name: "mn-linux-support".into(),
            bytes: linux_support::emit_linux_support_object_for(target)?,
        });
        drop(support);
        let uses_net = units.iter().any(|u| {
            u.host_imports
                .iter()
                .any(|h| h.symbol.starts_with("platform.net."))
        });
        if platform_route {
            let _shim = detail::stage("platform_shim");
            objects.push(ObjectInput {
                name: "mn-platform-shim-elf".into(),
                bytes: platform_io_linux::emit_platform_shim_elf_for(target, true)?,
            });
        }
        if lang_err {
            let _shim = detail::stage("error_shim");
            objects.push(ObjectInput {
                name: "mn-lang-error-shim-elf".into(),
                bytes: console::emit_lang_error_shim_elf_for(target, false, lang_nonce)?,
            });
        }
        if report_wide_exit && lang_nonce != 0 {
            let _shim = detail::stage("exit_shim");
            objects.push(ObjectInput {
                name: "mn-lang-exit-shim-elf".into(),
                bytes: console::emit_lang_exit_shim_elf_for(target, lang_nonce)?,
            });
        }
        let knobs = WrapperKnobs {
            lang_error: lang_err,
            bind_platform_ledger: platform_route,
            net_drain: uses_net,
            ..WrapperKnobs::default()
        };
        let _wrapper = detail::stage("wrapper");
        let wrapper = collections_lower::emit_wrapper_impl(
            &entry_meta.symbol,
            &knobs,
            None,
            &[],
            0,
            ExitMode::Cell,
            target,
            report_wide_exit && lang_nonce != 0,
        )?;
        Ok((objects, wrapper))
    })();
    trace.emit_ms = t.elapsed().as_millis() as u64;
    drop(phase);
    let (objects, wrapper) = emit_result?;
    detail::objects(&objects, &wrapper, &units);
    trace.last_stage = "link".into();
    let phase = detail::stage("link");
    let t = std::time::Instant::now();
    let link_result: Result<_, MnError> = (|| {
        if target == TargetDesc::LINUX_AARCH64 {
            let link = link_driver::link_arm(
                &objects,
                &wrapper,
                workdir,
                link_driver::ArmRuntime::Language {
                    archive: collections_lib_linux,
                    output: out_elf,
                    extra_libs: &[],
                    allow_multiple_definition: false,
                },
            )?;
            return Ok((lang_err, Some(link)));
        }
        let linked = link_driver::link_elf_with_libs(
            &objects,
            &wrapper,
            MnOsTarget::LinuxGnu.link_entry(),
            workdir,
            &[collections_lib_linux.to_path_buf()],
            "plan1063-linux-stdlib",
        )?;
        publish_and_audit(&linked.exe_path, out_elf)?;
        Ok((lang_err, None))
    })();
    trace.link_ms = t.elapsed().as_millis() as u64;
    drop(phase);
    link_result
}

#[cfg(all(test, target_os = "linux", target_arch = "aarch64"))]
#[path = "../tests/cases/plan1338_spark.rs"]
pub(crate) mod spark_1338;

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn test_workdir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("plan1258-linux-lang-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// PLAN-1448: the semantic compiler's `vnm + ".move"` argument pattern
    /// must release the concat operand views before the same owned local is
    /// moved into a later argument of the enclosing call.
    #[test]
    fn text_concat_temp_view_releases_before_later_move_argument() {
        let src = "fn pick(text Str, first Str, second Str) Str { return first }\nfn main() int { let v = \"x\"; let r = pick(\"\", v + \".y\", v); return r.len() }";
        let compiled = ace_core::source::compile_aggregates_source(src, "mn.at", &[])
            .expect("source compiles");
        let mir = ace_lowering::lower_checked_closures(&compiled.checked, "main", 7)
            .expect("lowered MIR");
        ace_av_core::verify_mir(&mir).expect("concat temporary view must end before the move");
        assert!(mir.funcs.iter().any(|f| f.blocks.iter().any(|b| b
            .instrs
            .iter()
            .any(|i| matches!(i, ace_av_core::mir::MirInstr::BorrowEnd { .. })))));
    }

    /// PLAN-1448: the authorized platform route carries the semantic
    /// compiler's wide scalar signatures and checked I64 negation; both
    /// must reach real ARM64 object emission.
    #[test]
    fn platform_route_emits_wide_scalar_signatures_and_i64_negation() {
        let src = "fn max_u64() u64 { return 18446744073709551615u64 }\nfn neg64(x i64) i64 { return -x }\nfn main() int { return 7 }";
        let compiled = ace_core::source::compile_aggregates_source(src, "mn.at", &[])
            .expect("wide scalar source compiles");
        let mir = ace_lowering::lower_checked_closures(&compiled.checked, "main", 8)
            .expect("wide scalar source lowers");
        let units = ace_av::cache::split_units(&mir).expect("split units");
        let mut seen = std::collections::BTreeSet::new();
        for unit in &units {
            let name = unit.funcs[0].name.clone();
            seen.insert(name.clone());
            if name.contains("max_u64")
                || name.contains("neg64")
                || name == "main"
                || name.ends_with("_main")
            {
                crate::closures_lower::emit_unit_elf_for(
                    crate::mn_target::TargetDesc::LINUX_AARCH64,
                    unit,
                    false,
                    true,
                )
                .unwrap_or_else(|e| panic!("emit {name}: {e:?}"));
            }
        }
        assert!(seen.iter().any(|n| n.contains("max_u64")), "{seen:?}");
        assert!(seen.iter().any(|n| n.contains("neg64")), "{seen:?}");
    }

    #[test]
    fn d1251_01_adapter_error_emits_verifiable_source_diagnostic() {
        let src = "fn helper() int { return 1 }";
        let dir = test_workdir("adapter");
        let out_elf = dir.join("out.elf");
        let missing_lib = dir.join("nonexistent.a");
        let outcome = build_direct_ac_linux(
            "ac/mir-native-language-v1",
            src,
            "d_main",
            &[],
            &dir,
            &out_elf,
            &missing_lib,
            &missing_lib,
            0,
        );
        let _ = std::fs::remove_dir_all(&dir);
        match outcome {
            LinuxAcBuildOutcome::Diagnosed {
                code, source_error, ..
            } => {
                assert_eq!(code, "mn.unsupported.adapter");
                let se = source_error.expect("must carry mn.source-diagnostic/1");
                assert_eq!(se.schema, "mn.source-diagnostic/1");
                assert_eq!(se.source_sha256, sd::sha256_hex(src.as_bytes()));
                assert_eq!(se.causes[0].stage, "verify");
                assert_eq!(se.causes[0].code, "mn.unsupported.adapter");
            }
            other => panic!("expected Diagnosed, got {other:?}"),
        }
    }

    #[test]
    fn d1251_01_non_source_build_failure_remains_error_not_diagnosed() {
        let src = "fn main() int { return 1 }";
        let dir = test_workdir("missing-lib");
        let out_elf = dir.join("out.elf");
        let missing_lib = dir.join("nonexistent.a");
        let outcome = build_direct_ac_linux(
            "ac/mir-native-language-v1",
            src,
            "d_main",
            &[],
            &dir,
            &out_elf,
            &missing_lib,
            &missing_lib,
            0,
        );
        let _ = std::fs::remove_dir_all(&dir);
        assert!(
            matches!(outcome, LinuxAcBuildOutcome::Error { .. }),
            "expected Error for missing runtime lib, got {outcome:?}"
        );
    }

    #[test]
    fn oversized_source_remains_error_not_diagnosed() {
        let big = "a".repeat(config::MAX_INPUT_BYTES + 1);
        let dir = test_workdir("oversized");
        let out_elf = dir.join("out.elf");
        let missing_lib = dir.join("nonexistent.a");
        let outcome = build_direct_ac_linux(
            "ac/mir-native-language-v1",
            &big,
            "d_main",
            &[],
            &dir,
            &out_elf,
            &missing_lib,
            &missing_lib,
            0,
        );
        let _ = std::fs::remove_dir_all(&dir);
        match outcome {
            LinuxAcBuildOutcome::Error { code, .. } => {
                assert_eq!(code, "mn.unsupported.input-size");
            }
            other => panic!("expected Error, got {other:?}"),
        }
    }

    #[test]
    fn wide_exit_shim_emits_valid_elf64_symbol() {
        let bytes = console::emit_lang_exit_shim_elf(0x0123456789abcdef).unwrap();
        assert!(bytes.starts_with(b"\x7fELF"), "expected ELF object");
        let parsed = cranelift_object::object::File::parse(&*bytes).unwrap();
        use cranelift_object::object::Object as _;
        use cranelift_object::object::ObjectSymbol as _;
        assert!(parsed
            .symbols()
            .any(|s| s.name() == Ok(console::LANG_EXIT_REPORT_SYMBOL)));
    }

    #[test]
    fn auto_script_virtual_path_enables_script_dialect_and_preserves_path() {
        let src = "fn main() int {\n    let values = { missing: null }\n    try {\n        return values.missing + 1\n    } catch err {\n        return 42\n    }\n    return 0\n}\n";
        let dir = test_workdir("auto-script-path");
        let out_elf = dir.join("out.elf");
        let missing_lib = dir.join("nonexistent.a");
        let outcome = build_direct_ac_linux_with_path(
            "ac/mir-native-language-v1",
            src,
            "errors.as",
            "d_main",
            &["ac.source.language.av/v1".into()],
            &dir,
            &out_elf,
            &missing_lib,
            &missing_lib,
            0,
        );
        let _ = std::fs::remove_dir_all(&dir);
        // Script dialect compiles past Bind/lowering and reaches link step (missing_lib Error),
        // NOT Diagnosed(Bind/source.nil-op).
        assert!(
            matches!(outcome, LinuxAcBuildOutcome::Error { .. }),
            "expected link Error after auto-script compilation succeeded, got {outcome:?}"
        );
    }

    #[test]
    fn mir_verify_use_after_move_emits_verifiable_source_diagnostic() {
        let src = "fn main() int {\n    let a = List<int>.new()\n    let b = a.move\n    return a.len()\n}\n";
        let dir = test_workdir("mir-verify-uam");
        let out_elf = dir.join("out.elf");
        let missing_lib = dir.join("nonexistent.a");
        let outcome = build_direct_ac_linux(
            "ac/mir-native-language-v1",
            src,
            "d_main",
            &["ac.source.language.av/v1".into()],
            &dir,
            &out_elf,
            &missing_lib,
            &missing_lib,
            0,
        );
        let _ = std::fs::remove_dir_all(&dir);
        match outcome {
            LinuxAcBuildOutcome::Diagnosed {
                code, source_error, ..
            } => {
                assert_eq!(code, "mir.use-after-move");
                let se = source_error.expect("must carry mn.source-diagnostic/1");
                assert_eq!(se.causes[0].stage, "verify");
                assert_eq!(se.causes[0].code, "mir.use-after-move");
            }
            other => panic!("expected Diagnosed mir.use-after-move, got {other:?}"),
        }
    }

    #[test]
    fn scalar_escalating_text_record_domain_uses_closures_lowering() {
        let src = "type P { text Str }\nfn consume(move p P) int { if p.text == \"ok\" { return 42 }; return 0 }\nfn main() int { let p = P(\"ok\".clone()); return consume(p.move) }\n";
        let dir = test_workdir("scalar-text-record");
        let out_elf = dir.join("out.elf");
        let missing_lib = dir.join("nonexistent.a");
        let outcome = build_direct_ac_linux(
            "ac/mir-native-scalar-v1",
            src,
            "d_main",
            &[],
            &dir,
            &out_elf,
            &missing_lib,
            &missing_lib,
            0,
        );
        let _ = std::fs::remove_dir_all(&dir);
        // Reaches link step (missing_lib Error), NOT Diagnosed(lower.domain).
        assert!(
            matches!(outcome, LinuxAcBuildOutcome::Error { .. }),
            "expected link Error after text-record lowering succeeded, got {outcome:?}"
        );
    }

    #[test]
    fn scheduler_task_routes_to_sched_arm_instead_of_native_unsupported() {
        let src = "task Q { on { n int -> { reply(n + 1) } } }\nfn main() int { let h = Task.spawn(\"Q\", 1); let n = h.ask(41).wait; h.stop(); return n }\n";
        let dir = test_workdir("sched-arm");
        let out_elf = dir.join("out.elf");
        let missing_lib = dir.join("nonexistent-sched.a");
        let outcome = build_direct_ac_linux_with_sched(
            "ac/mir-native-language-v1",
            src,
            "mn.at",
            "d_main",
            &["ac.source.language.av/v1".into()],
            &dir,
            &out_elf,
            &missing_lib,
            &missing_lib,
            Some(&missing_lib),
            0,
        );
        let _ = std::fs::remove_dir_all(&dir);
        assert!(
            matches!(outcome, LinuxAcBuildOutcome::Error { .. }),
            "expected link Error after scheduler ELF emission succeeded, got {outcome:?}"
        );
    }

    #[test]
    fn arm64_extra_archive_rejects_wrong_machine_and_preserves_previous_elf() {
        let dir = test_workdir("arm64-wrong-extra-lib");
        let fake_lib = dir.join("libwrong.a");
        std::fs::write(&fake_lib, b"not-an-archive").unwrap();
        let out_elf = dir.join("out.elf");
        std::fs::write(&out_elf, b"OLD_ELF_BYTES").unwrap();
        let res = build_direct_ac_linux_for_target(
            TargetDesc::LINUX_AARCH64,
            "ac/mir-native-language-v1",
            "fn main() int { return 7 }",
            "main.at",
            "d_main",
            &[],
            &dir,
            &out_elf,
            &fake_lib,
            &fake_lib,
            None,
            None,
            std::slice::from_ref(&fake_lib),
            0x8000_0000_0000_0001,
        );
        assert!(
            matches!(res, LinuxAcBuildOutcome::Error { .. }),
            "expected Error for wrong-machine archive, got {res:?}"
        );
        assert_eq!(
            std::fs::read(&out_elf).unwrap(),
            b"OLD_ELF_BYTES",
            "previous output ELF must remain untouched on rejection"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn arm64_link_with_foreign_rejects_x86_64_archive_and_preserves_prior_elf() {
        let dir = test_workdir("arm64-foreign-x64-archive");
        let x64_obj =
            linux_support::emit_linux_support_object_for(TargetDesc::LINUX_X86_64).unwrap();
        let mut x64_ar = b"!<arch>\n".to_vec();
        let hdr = format!(
            "{:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n",
            "x64_member.o",
            "0",
            "0",
            "0",
            "100644",
            x64_obj.len()
        );
        x64_ar.extend_from_slice(hdr.as_bytes());
        x64_ar.extend_from_slice(&x64_obj);
        if x64_obj.len() % 2 == 1 {
            x64_ar.push(b'\n');
        }
        let x64_lib = dir.join("libx64.a");
        std::fs::write(&x64_lib, &x64_ar).unwrap();
        assert!(
            TargetDesc::LINUX_AARCH64
                .check_runtime_archive_bytes(&x64_lib, &x64_ar)
                .is_err(),
            "check_runtime_archive_bytes must reject EM_X86_64 archive for AArch64"
        );

        let arm_obj =
            linux_support::emit_linux_support_object_for(TargetDesc::LINUX_AARCH64).unwrap();
        let mut arm_ar = b"!<arch>\n".to_vec();
        let arm_hdr = format!(
            "{:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n",
            "arm_member.o",
            "0",
            "0",
            "0",
            "100644",
            arm_obj.len()
        );
        arm_ar.extend_from_slice(arm_hdr.as_bytes());
        arm_ar.extend_from_slice(&arm_obj);
        if arm_obj.len() % 2 == 1 {
            arm_ar.push(b'\n');
        }
        let arm_lib = dir.join("libarm64.a");
        std::fs::write(&arm_lib, &arm_ar).unwrap();
        TargetDesc::LINUX_AARCH64
            .check_runtime_archive_bytes(&arm_lib, &arm_ar)
            .expect("valid AArch64 archive must pass");

        let link_dir = dir.join("link");
        std::fs::create_dir_all(&link_dir).unwrap();
        let prior_elf = link_dir.join("out.elf");
        std::fs::write(&prior_elf, b"PRIOR_GOOD_ELF").unwrap();
        let wrapper = emit::emit_language_wrapper_for(
            TargetDesc::LINUX_AARCH64,
            "mn_main",
            false,
            false,
            false,
        )
        .unwrap();
        let res = link_driver::link_aarch64_elf_with_foreign(
            &[ObjectInput {
                name: "_start".into(),
                bytes: arm_obj,
            }],
            &wrapper,
            &link_dir,
            None,
            std::slice::from_ref(&x64_lib),
        );
        assert!(
            res.is_err(),
            "x86_64 archive must be refused before linking"
        );
        assert_eq!(
            std::fs::read(&prior_elf).unwrap(),
            b"PRIOR_GOOD_ELF",
            "prior out.elf must remain intact on wrong-machine refusal"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn make_arm64_object(defs: &[&str], undefs: &[&str]) -> Vec<u8> {
        use cranelift_object::object::write::{Object, Symbol as WriteSymbol, SymbolSection};
        use cranelift_object::object::{
            Architecture, BinaryFormat, Endianness, SectionKind, SymbolFlags, SymbolKind,
            SymbolScope,
        };
        let mut obj = Object::new(BinaryFormat::Elf, Architecture::Aarch64, Endianness::Little);
        let text = obj.add_section(Vec::new(), b".text".to_vec(), SectionKind::Text);
        // Single `ret` (0xd65f03c0) per defined function so section & symbol sizes are valid.
        let ret_insn = 0xd65f03c0u32.to_le_bytes();
        for name in defs {
            let sym = obj.add_symbol(WriteSymbol {
                name: name.as_bytes().to_vec(),
                value: 0,
                size: 4,
                kind: SymbolKind::Text,
                scope: SymbolScope::Linkage,
                weak: false,
                section: SymbolSection::Section(text),
                flags: SymbolFlags::None,
            });
            obj.add_symbol_data(sym, text, &ret_insn, 4);
        }
        for name in undefs {
            obj.add_symbol(WriteSymbol {
                name: name.as_bytes().to_vec(),
                value: 0,
                size: 0,
                kind: SymbolKind::Text,
                scope: SymbolScope::Linkage,
                weak: false,
                section: SymbolSection::Undefined,
                flags: SymbolFlags::None,
            });
        }
        obj.write().expect("write synthetic arm64 object")
    }

    fn make_gnu_ar(member_name: &str, member_bytes: &[u8]) -> Vec<u8> {
        let mut ar = b"!<arch>\n".to_vec();
        let hdr = format!(
            "{:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n",
            member_name,
            "0",
            "0",
            "0",
            "100644",
            member_bytes.len()
        );
        ar.extend_from_slice(hdr.as_bytes());
        ar.extend_from_slice(member_bytes);
        if member_bytes.len() % 2 == 1 {
            ar.push(b'\n');
        }
        ar
    }

    #[test]
    fn arm64_extra_archive_rejects_runtime_impersonation_and_preserves_previous_elf() {
        let dir = test_workdir("arm64-impersonate-runtime");
        let rt_ar = dir.join("libfake_rt.a");
        let rt_obj = make_arm64_object(&["ace_async_port_open", "ace_foreign_fail"], &[]);
        std::fs::write(&rt_ar, make_gnu_ar("rt.o", &rt_obj)).unwrap();

        let imposter_ar = dir.join("libimposter.a");
        let imposter_obj = make_arm64_object(&["twice", "ace_async_port_open"], &[]);
        std::fs::write(&imposter_ar, make_gnu_ar("imposter.o", &imposter_obj)).unwrap();

        let out_elf = dir.join("out.elf");
        std::fs::write(&out_elf, b"PRIOR_ELF_IMP").unwrap();
        let support =
            linux_support::emit_linux_support_object_for(TargetDesc::LINUX_AARCH64).unwrap();
        let wrapper = emit::emit_language_wrapper_for(
            TargetDesc::LINUX_AARCH64,
            "mn_main",
            false,
            false,
            false,
        )
        .unwrap();
        let unit = make_arm64_object(&["mn_main"], &["twice", "ace_async_port_open"]);
        let err = link_driver::link_arm(
            &[
                ObjectInput {
                    name: "mn-linux-support".into(),
                    bytes: support,
                },
                ObjectInput {
                    name: "mn-unit".into(),
                    bytes: unit,
                },
            ],
            &wrapper,
            &dir,
            link_driver::ArmRuntime::Language {
                archive: &rt_ar,
                output: &out_elf,
                extra_libs: std::slice::from_ref(&imposter_ar),
                allow_multiple_definition: true,
            },
        )
        .expect_err("external archive defining ace_async_port_open must be rejected");
        assert_eq!(err.code(), "mn.unsupported.target-runtime");
        assert!(
            err.message().contains("ace_async_port_open")
                && err.message().contains("runtime impersonation"),
            "unexpected error: {}",
            err.message()
        );
        assert_eq!(std::fs::read(&out_elf).unwrap(), b"PRIOR_ELF_IMP");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn arm64_extra_archive_rejects_pthread_provider_and_preserves_previous_elf() {
        let dir = test_workdir("arm64-pthread-provider");
        let rt_ar = dir.join("librt.a");
        let rt_obj = make_arm64_object(&["ace_async_port_open", "ace_foreign_fail"], &[]);
        std::fs::write(&rt_ar, make_gnu_ar("rt.o", &rt_obj)).unwrap();

        let pthread_ar = dir.join("libcb_pthread.a");
        let pthread_obj = make_arm64_object(&["twice"], &["pthread_create", "pthread_join"]);
        std::fs::write(&pthread_ar, make_gnu_ar("callbacks.o", &pthread_obj)).unwrap();

        let out_elf = dir.join("out.elf");
        std::fs::write(&out_elf, b"PRIOR_ELF_PTH").unwrap();
        let support =
            linux_support::emit_linux_support_object_for(TargetDesc::LINUX_AARCH64).unwrap();
        let wrapper = emit::emit_language_wrapper_for(
            TargetDesc::LINUX_AARCH64,
            "mn_main",
            false,
            false,
            false,
        )
        .unwrap();
        let unit = make_arm64_object(&["mn_main"], &["twice", "ace_async_port_open"]);
        let err = link_driver::link_arm(
            &[
                ObjectInput {
                    name: "mn-linux-support".into(),
                    bytes: support,
                },
                ObjectInput {
                    name: "mn-unit".into(),
                    bytes: unit,
                },
            ],
            &wrapper,
            &dir,
            link_driver::ArmRuntime::Language {
                archive: &rt_ar,
                output: &out_elf,
                extra_libs: std::slice::from_ref(&pthread_ar),
                allow_multiple_definition: true,
            },
        )
        .expect_err("static provider requiring pthread_create must be rejected by name");
        assert_eq!(err.code(), "mn.unsupported.target-runtime");
        assert!(
            err.message().contains("pthread_create"),
            "error must name pthread_create, got: {}",
            err.message()
        );
        assert_eq!(std::fs::read(&out_elf).unwrap(), b"PRIOR_ELF_PTH");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn arm64_runtime_archive_rejects_missing_port_or_posix_imports_and_preserves_elf() {
        let dir = test_workdir("arm64-missing-or-posix-rt");
        let missing_rt = dir.join("libmissing_port.a");
        let missing_obj = make_arm64_object(&["ac_rt_summary"], &[]);
        std::fs::write(&missing_rt, make_gnu_ar("text.o", &missing_obj)).unwrap();

        let posix_rt = dir.join("libposix_rt.a");
        let posix_obj = make_arm64_object(
            &["ace_async_port_open", "ace_foreign_fail"],
            &["pthread_mutex_lock", "clock_gettime"],
        );
        std::fs::write(&posix_rt, make_gnu_ar("posix.o", &posix_obj)).unwrap();

        let out_elf = dir.join("out.elf");
        std::fs::write(&out_elf, b"PRIOR_ELF_RT").unwrap();
        let support =
            linux_support::emit_linux_support_object_for(TargetDesc::LINUX_AARCH64).unwrap();
        let wrapper = emit::emit_language_wrapper_for(
            TargetDesc::LINUX_AARCH64,
            "mn_main",
            false,
            false,
            false,
        )
        .unwrap();
        let unit = make_arm64_object(&["mn_main"], &["ace_async_port_open", "ace_foreign_fail"]);
        let objs = [
            ObjectInput {
                name: "mn-linux-support".into(),
                bytes: support,
            },
            ObjectInput {
                name: "mn-unit".into(),
                bytes: unit,
            },
        ];

        let err1 = link_driver::link_arm(
            &objs,
            &wrapper,
            &dir,
            link_driver::ArmRuntime::Language {
                archive: &missing_rt,
                output: &out_elf,
                extra_libs: &[],
                allow_multiple_definition: false,
            },
        )
        .expect_err("runtime missing ace_async_port_open must be rejected");
        assert_eq!(err1.code(), "mn.unsupported.target-runtime");
        assert!(
            err1.message()
                .contains("no admitted definition of ace_async_port_open"),
            "unexpected missing-port error: {}",
            err1.message()
        );
        assert_eq!(std::fs::read(&out_elf).unwrap(), b"PRIOR_ELF_RT");

        let err2 = link_driver::link_arm(
            &objs,
            &wrapper,
            &dir,
            link_driver::ArmRuntime::Language {
                archive: &posix_rt,
                output: &out_elf,
                extra_libs: &[],
                allow_multiple_definition: false,
            },
        )
        .expect_err("runtime archive requiring pthread_mutex_lock must be rejected");
        assert_eq!(err2.code(), "mn.unsupported.target-runtime");
        assert!(
            err2.message().contains("pthread_mutex_lock")
                || err2.message().contains("clock_gettime"),
            "unexpected posix-rt error: {}",
            err2.message()
        );
        assert_eq!(std::fs::read(&out_elf).unwrap(), b"PRIOR_ELF_RT");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
