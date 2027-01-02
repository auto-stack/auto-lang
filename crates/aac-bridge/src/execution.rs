use crate::experiment::{AdmittedExperiment, NonApplicableObjectWitness, ObjectWitness};
use crate::foreign::Provider;
use crate::protocol::{hash_bytes, CtFacts, Object, SourceSpan};
use crate::ForeignPermit;
use crate::{
    Domains, Failure, FailureKind, Mode, NativeRuntime, Outcome, Request, Value, RESPONSE_CAP,
};
use ace_av_core::abc::{decode_abc, AbcDecodeError};
use ace_av_core::abc_verify::AbcAdmissionError;
use ace_av_core::av::{CancelFlag, ExecLimits};
use ace_av_core::contract::TEXT_RUNTIME_CAPABILITY;
use ace_av_core::mir::{CalleeRef, MirGlobal, MirInstr, MirModule, MirType, OwnerScope};
use ace_av_core::{ExecOutcome, MirVerifyError, Value as AvValue};
use ace_native::{emit, MnError};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub(crate) struct ExperimentRunReport {
    pub readback: ace_native::gen1_codegen::Readback,
    pub collection_units: Vec<ObjectWitness>,
    pub non_applicable_objects: Vec<NonApplicableObjectWitness>,
    pub wrapper: ObjectWitness,
    pub runtime: NativeRuntime,
    pub fn_cache: Option<crate::fn_cache::FnCacheWitness>,
    pub parallel: Option<crate::parallel::ParallelWitness>,
}

pub(crate) fn run(
    request: Request,
    bytes: Vec<u8>,
    started: Instant,
    permit: Option<&ForeignPermit>,
) -> Result<(Outcome, Vec<u8>), Failure> {
    let (outcome, payload, _) = run_inner(request, bytes, started, permit, None)?;
    Ok((outcome, payload))
}

pub(crate) fn run_with_experiment(
    request: Request,
    bytes: Vec<u8>,
    started: Instant,
    experiment: &AdmittedExperiment,
) -> Result<(Outcome, Vec<u8>, ExperimentRunReport), Failure> {
    let (outcome, payload, report) = run_inner(request, bytes, started, None, Some(experiment))?;
    let report = report.ok_or_else(|| {
        Failure::admission(
            "bridge.experiment-mode",
            "experimental codegen did not hit the Spark collections emitter",
        )
    })?;
    Ok((outcome, payload, report))
}

fn run_inner(
    request: Request,
    bytes: Vec<u8>,
    started: Instant,
    permit: Option<&ForeignPermit>,
    experiment: Option<&AdmittedExperiment>,
) -> Result<(Outcome, Vec<u8>, Option<ExperimentRunReport>), Failure> {
    let spark = cfg!(all(
        target_os = "linux",
        target_arch = "aarch64",
        target_env = "gnu"
    ));
    let linux_amd64 = cfg!(all(
        target_os = "linux",
        target_arch = "x86_64",
        target_env = "gnu"
    ));
    if let Some(exp) = experiment {
        if !spark
            || request.external_provider.is_some()
            || request.mode != exp.config.mode
            || request.domains.target != exp.config.target
            || request.domains.abi != exp.config.abi
        {
            return Err(Failure::admission(
                "bridge.experiment-mode",
                "request mode, target, ABI, or provider does not match experimental codegen config",
            ));
        }
    }
    let expected = if spark {
        Domains::spark(request.mode)
    } else if linux_amd64 {
        Domains::linux_amd64(request.mode)
    } else if cfg!(all(windows, target_arch = "x86_64", target_env = "msvc")) {
        Some(Domains::windows(request.mode))
    } else {
        None
    };
    if expected.as_ref() != Some(&request.domains) {
        return Err(Failure::admission(
            "bridge.domains",
            "build, host, target, execution domain or ABI is outside the local service contract",
        ));
    }
    if linux_amd64
        && (request.external_provider.is_some()
            || request.options.observe_lifecycle
            || request.options.lang_nonce != 0)
    {
        return Err(Failure::admission(
            "bridge.domains",
            "AMD64 native objects require stateless, unobserved execution without foreign bindings",
        ));
    }
    if spark && request.external_provider.is_some() && request.mode != Mode::NativeObjects {
        return Err(Failure::admission(
            "bridge.foreign-domain",
            "Spark AAC services only admit external providers in native-object mode",
        ));
    }
    remaining(&request, started)?;
    let abc_len = bytes.len();
    let mut decoded = decode_abc(&bytes).map_err(abc_decode_failure)?;
    // PLAN-1488: release raw ABC payload immediately after decode, before
    // MIR verification and per-unit splitting allocate their structures.
    drop(bytes);
    let module = &mut decoded.module;
    let expected_schema = match module.profile.as_str() {
        ace_av_core::contract::AV_PROFILE => ace_av_core::contract::MIR_SCHEMA,
        ace_av_core::contract::AV_DATA_PROFILE => ace_av_core::contract::MIR_DATA_SCHEMA,
        ace_av_core::contract::AV_OWNED_PROFILE => ace_av_core::contract::MIR_OWNED_SCHEMA,
        ace_av_core::contract::AV_COLLECTIONS_PROFILE => {
            ace_av_core::contract::MIR_COLLECTIONS_SCHEMA
        }
        ace_av_core::contract::AV_CLOSURES_PROFILE => ace_av_core::contract::MIR_CLOSURES_SCHEMA,
        ace_av_core::contract::AV_DYNAMIC_PROFILE => ace_av_core::contract::MIR_DYNAMIC_SCHEMA,
        ace_av_core::contract::AV_ENTRY_UNIT_PROFILE => {
            ace_av_core::contract::MIR_ENTRY_UNIT_SCHEMA
        }
        ace_av_core::contract::AV_HOST_CONSOLE_PROFILE => {
            ace_av_core::contract::MIR_HOST_CONSOLE_SCHEMA
        }
        _ => {
            return Err(Failure::admission(
                "bridge.mir-profile",
                "unsupported ABC family",
            ))
        }
    };
    if request.mir_schema != expected_schema || request.owner.is_empty() {
        return Err(Failure::admission(
            "bridge.mir-identity",
            "logical MIR schema or owner differs from the request's admitted profile",
        ));
    }
    if request.capabilities != module.capabilities {
        return Err(Failure::admission(
            "bridge.capability",
            "request capabilities differ from the typed closure",
        ));
    }
    let foreign = match request.external_provider {
        Some(hash) if matches!(request.mode, Mode::CompileTime | Mode::NativeObjects) => {
            Some(permit.filter(|permit| permit.hash == hash).ok_or_else(|| {
                Failure::admission(
                    "bridge.foreign-authority",
                    "no matching host-owned provider binding is installed",
                )
            })?)
        }
        Some(_) => {
            return Err(Failure::admission(
                "bridge.foreign-domain",
                "foreign provider binding requires the native-object or CT execution domain",
            ))
        }
        None => None,
    };
    if request.mode == Mode::NativeHostedCollections {
        let grants: BTreeSet<String> = module.capabilities.iter().cloned().collect();
        let imports_ok = module.host_imports.iter().all(|hi| {
            ace_av_core::platform_io::lookup_symbol(&hi.symbol).is_some_and(|spec| {
                spec.category != ace_av_core::platform_io::CATEGORY_NET
                    && ace_av_core::platform_io::capability_satisfied(
                        &grants,
                        spec.capability,
                        &hi.symbol,
                    )
            })
        });
        let caps_ok = module.capabilities.iter().all(|cap| {
            pure_capability(cap)
                || module.host_imports.iter().any(|hi| {
                    ace_av_core::platform_io::lookup_symbol(&hi.symbol).is_some_and(|spec| {
                        spec.category != ace_av_core::platform_io::CATEGORY_NET
                            && (cap == spec.capability
                                || (cap == ace_av_core::platform_io::CAP_PROC_ARGV
                                    && spec.capability == ace_av_core::platform_io::CAP_PROC))
                    })
                })
        });
        if !imports_ok || !caps_ok {
            return Err(Failure::admission(
                "bridge.capability",
                "hosted collections mode admits only declared non-net platform imports and capabilities",
            ));
        }
    } else if request.mode != Mode::NativeScheduler
        && (!module.host_imports.is_empty()
            || module.capabilities.iter().any(|cap| {
                !pure_capability(cap)
                    && !(foreign.is_some()
                        && matches!(
                            cap.as_str(),
                            ace_foreign_contract::manual::SOURCE_CAP
                                | ace_foreign_contract::resource::RESOURCE_CAP
                        ))
            }))
    {
        return Err(Failure::admission(
            "bridge.capability",
            "the selected service rejects undeclared or ambient host imports",
        ));
    }
    if module.is_unit {
        return Err(Failure::admission(
            "bridge.closure",
            "service requires a complete closure, not a detached unit",
        ));
    }
    bind_program_state(&request, module)?;
    let owner = OwnerScope {
        schema: request.mir_schema.clone(),
        module: request.owner.clone(),
    };
    if let (Mode::NativeObjects, Some(permit)) = (request.mode, foreign) {
        if !module.globals.is_empty() || !module.init.is_empty() {
            return Err(Failure::admission(
                "bridge.foreign-program-state",
                "native foreign emission requires a stateless closure",
            ));
        }
        let authority = permit.admit(module, false)?;
        let checked =
            ace_av_core::abc_verify::verify_abc_native_foreign(decoded, &owner, &authority)
                .map_err(abc_admission_failure)?;
        let _provider = permit.verified_image()?;
        remaining(&request, started)?;
        if spark {
            let (outcome, payload) =
                spark_foreign_objects(checked.module(), &authority, request.options.lang_nonce)?;
            return Ok((outcome, payload, None));
        }
        let (outcome, payload) = native_objects(
            checked.module(),
            Mode::NativeObjects,
            Some(&authority),
            false,
            0,
        )?;
        return Ok((outcome, payload, None));
    }
    let (loaded, provider) = if let Some(permit) = foreign {
        if !module.globals.is_empty() || !module.init.is_empty() {
            return Err(Failure::admission(
                "bridge.foreign-program-state",
                "foreign CT runs in one checked stateless closure",
            ));
        }
        permit.admit(module, true)?;
        module.owner = owner.clone();
        for function in &mut module.funcs {
            function.owner = owner.clone();
        }
        ace_av_core::verify_mir(module)
            .map_err(|error| abc_admission_failure(AbcAdmissionError::Verify(error)))?;
        remaining(&request, started)?;
        let provider = permit.load(module)?;
        let loaded = ace_av_core::abc_verify::verify_abc_foreign(decoded, &owner, &provider.stubs)
            .map_err(abc_admission_failure)?;
        (loaded, Some(provider))
    } else {
        (
            ace_av_core::verify_abc(decoded, &owner).map_err(abc_admission_failure)?,
            None,
        )
    };
    if !loaded.executable() {
        return Err(Failure::admission(
            "bridge.closure",
            "a complete closure with resolved functions is required",
        ));
    }
    // PLAN-1142 T-03: object generation alone takes the size-tiered ceiling;
    // admission above stayed on the mode's base budget.
    let budget = remaining_for(&request, abc_len, started)?;
    #[cfg(test)]
    EXECUTION_ENTRIES.with(|entries| entries.set(entries.get() + 1));
    match request.mode {
        Mode::NativeObjects if linux_amd64 => {
            let (o, p) = linux_amd64_objects(&loaded)?;
            Ok((o, p, None))
        }
        Mode::NativeObjects if spark => {
            let (o, p) = spark_objects(loaded.module(), request.options.lang_nonce)?;
            Ok((o, p, None))
        }
        Mode::NativeCollections | Mode::NativeHostedCollections if spark => {
            spark_collections_objects(
                loaded,
                request.mode,
                request.options.observe_lifecycle,
                request.options.lang_nonce,
                experiment,
            )
        }
        Mode::NativeObjects | Mode::NativeCollections | Mode::NativeHostedCollections => {
            let (o, p) = native_objects(
                loaded.module(),
                request.mode,
                None,
                request.options.observe_lifecycle,
                request.options.lang_nonce,
            )?;
            Ok((o, p, None))
        }
        Mode::NativeScheduler => {
            let (o, p) = native_scheduler(loaded.module())?;
            Ok((o, p, None))
        }
        Mode::CompileTime => ct(&loaded, budget, provider).map(|(o, p)| (o, p, None)),
    }
}

fn pure_capability(capability: &str) -> bool {
    matches!(
        capability,
        TEXT_RUNTIME_CAPABILITY
            | "av.aggregates/1"
            | ace_av_core::contract::TEXT_CASE_CAPABILITY
            | ace_av_core::contract::GLOBAL_TAKE_CAPABILITY
            | ace_av_core::contract::LANGUAGE_VALUES_CAPABILITY
    )
}

fn bind_program_state(request: &Request, module: &mut MirModule) -> Result<(), Failure> {
    let mut names = BTreeSet::new();
    for global in &request.globals {
        if global.name.is_empty()
            || !names.insert(&global.name)
            || module.types.get(global.ty as usize).is_none()
        {
            return Err(Failure::admission(
                "bridge.global-declaration",
                "invalid name or type in the typed global table",
            ));
        }
    }
    let mut initializers = BTreeSet::new();
    for initializer in &request.initializers {
        let signature = module
            .funcs
            .get(*initializer as usize)
            .and_then(|function| module.sig_of(function.sig));
        if *initializer == module.entry
            || !initializers.insert(*initializer)
            || signature.is_none_or(|signature| !signature.params.is_empty())
        {
            return Err(Failure::admission(
                "bridge.initializer",
                "initializer must be a distinct zero-argument function in the closure",
            ));
        }
    }
    for (function_index, function) in module.funcs.iter().enumerate() {
        for instruction in function.blocks.iter().flat_map(|block| &block.instrs) {
            match instruction {
                MirInstr::Call {
                    callee: CalleeRef::Func(target),
                    ..
                }
                | MirInstr::CreateClosure {
                    callee: CalleeRef::Func(target),
                    ..
                }
                | MirInstr::SchedSpawn { callee: target, .. }
                | MirInstr::SchedGo { callee: target, .. }
                    if initializers.contains(target) =>
                {
                    return Err(Failure::admission(
                        "bridge.initializer-reference",
                        format!("{} refers to a startup-only initializer", function.name),
                    ));
                }
                _ => {}
            }
            let (global, may_write) = match instruction {
                MirInstr::GlobalGet { global, .. } => (*global, false),
                MirInstr::GlobalTake { global, .. } => (*global, true),
                MirInstr::GlobalSet { dst, global, .. } => {
                    let result = function
                        .slots
                        .get(*dst as usize)
                        .and_then(|slot| module.types.get(slot.ty as usize));
                    if !matches!(result, Some(MirType::I32)) {
                        return Err(Failure::admission(
                            "global.result-type",
                            format!("{} requires an i32 global store result", function.name),
                        ));
                    }
                    (*global, true)
                }
                _ => continue,
            };
            let decl = request.globals.get(global as usize).ok_or_else(|| {
                Failure::admission(
                    "global.reference",
                    format!("{} references absent cell #{global}", function.name),
                )
            })?;
            if may_write && !decl.mutable && !initializers.contains(&(function_index as u32)) {
                return Err(Failure::admission(
                    "global.immutable",
                    format!("{} writes immutable cell {}", function.name, decl.name),
                ));
            }
        }
    }
    module.globals = request
        .globals
        .iter()
        .map(|global| MirGlobal {
            name: global.name.clone(),
            ty: global.ty,
            mutable: global.mutable,
        })
        .collect();
    module.init.clone_from(&request.initializers);
    Ok(())
}

fn remaining(request: &Request, started: Instant) -> Result<Duration, Failure> {
    remaining_for(request, 0, started)
}

fn remaining_for(
    request: &Request,
    abc_bytes: usize,
    started: Instant,
) -> Result<Duration, Failure> {
    let max = request
        .mode
        .build_budget(abc_bytes)
        .min(Duration::from_millis(u64::from(
            request.options.remaining_ms,
        )));
    let left = max.saturating_sub(started.elapsed());
    if left.is_zero() {
        Err(Failure::resource(
            "bridge.deadline",
            "the request has no remaining wall budget",
        ))
    } else {
        Ok(left)
    }
}

fn abc_decode_failure(error: AbcDecodeError) -> Failure {
    match error {
        AbcDecodeError::Resource { kind, message } => Failure::resource(kind.code(), message),
        error => Failure::admission(error.code(), format!("{error:?}")),
    }
}

fn abc_admission_failure(error: AbcAdmissionError) -> Failure {
    match error {
        AbcAdmissionError::Verify(MirVerifyError::Resource { kind, message }) => {
            Failure::resource(kind.code(), message)
        }
        AbcAdmissionError::Verify(MirVerifyError::Invalid {
            code,
            message,
            span,
        })
        | AbcAdmissionError::Verify(MirVerifyError::Unsupported {
            code,
            message,
            span,
        }) => Failure {
            kind: FailureKind::Admission,
            code,
            message,
            span: span.map(SourceSpan::from),
        },
        AbcAdmissionError::Decode(error) => abc_decode_failure(error),
        AbcAdmissionError::Identity(message) => Failure::admission("bridge.abc-identity", message),
    }
}

fn native_failure(error: MnError) -> Failure {
    let kind = match &error {
        MnError::Unsupported(..) | MnError::Admit(..) => FailureKind::Admission,
        // PLAN-1223 added the verify-stage variant (a MIR refusal of the
        // program under compilation is an admission failure).
        MnError::MirVerify { .. } => FailureKind::Admission,
        MnError::Resource(..) => FailureKind::Resource,
        MnError::Source(..) | MnError::Backend(..) | MnError::Infra(..) => FailureKind::Tool,
    };
    Failure::new(kind, error.code(), error.message())
}

fn append_object(object: emit::UnitObject, payload: &mut Vec<u8>) -> Result<Object, Failure> {
    let len = object.bytes.len();
    if len > ace_native::config::MAX_COFF_BYTES
        || payload
            .len()
            .checked_add(len)
            .is_none_or(|len| len > RESPONSE_CAP)
    {
        return Err(Failure::resource(
            "bridge.object-bytes",
            "machine object output exceeds the existing native budget",
        ));
    }
    let hash = hash_bytes(&object.bytes);
    payload.extend_from_slice(&object.bytes);
    Ok(Object {
        symbol: object.symbol,
        imports: object.imports,
        len: len as u32,
        hash,
    })
}

fn standalone_profile(profile: &str, capabilities: &[String]) -> bool {
    use ace_av_core::contract::{AV_DATA_PROFILE, AV_PROFILE};
    matches!(profile, AV_PROFILE | AV_DATA_PROFILE)
        && capabilities.iter().all(|cap| cap == "av.aggregates/1")
}

#[test]
fn standalone_profile_rejects_extra_runtime_contracts() {
    use ace_av_core::contract::*;
    assert!(standalone_profile(AV_PROFILE, &[]));
    assert!(standalone_profile(
        AV_DATA_PROFILE,
        &["av.aggregates/1".into()]
    ));
    for profile in [
        AV_OWNED_PROFILE,
        AV_COLLECTIONS_PROFILE,
        AV_CLOSURES_PROFILE,
        AV_HOST_CONSOLE_PROFILE,
    ] {
        assert!(!standalone_profile(profile, &[]));
    }
    for cap in [
        TEXT_RUNTIME_CAPABILITY,
        TEXT_CASE_CAPABILITY,
        "platform.mem",
    ] {
        assert!(!standalone_profile(AV_DATA_PROFILE, &[cap.into()]));
    }
}

/// Share only emission of verified, self-contained objects across the local
/// GNU service and the explicit host-side cross-build. No target code runs.
pub fn linux_amd64_objects(
    loaded: &ace_av_core::abc_verify::LoadedModule,
) -> Result<(Outcome, Vec<u8>), Failure> {
    use ace_native::{config, linux_support, mn_target::TargetDesc, symbols};
    let m = loaded.module();
    if !loaded.executable()
        || m.is_unit
        || !m.host_imports.is_empty()
        || !m.globals.is_empty()
        || !m.init.is_empty()
        || !standalone_profile(&m.profile, &m.capabilities)
    {
        return Err(Failure::admission(
            "bridge.closure",
            "expected a stateless executable closure without host imports or runtime services",
        ));
    }
    let entry = &m.funcs[m.entry as usize];
    if !m.sig_of(entry.sig).is_some_and(|sig| {
        sig.params.is_empty() && matches!(m.types.get(sig.result as usize), Some(MirType::I32))
    }) {
        return Err(Failure::admission(
            "bridge.entry",
            "expected a zero-argument i32 entry",
        ));
    }
    let symbol = symbols::function_symbol(&m.owner, &entry.name);
    let mut payload = Vec::new();
    let mut units = Vec::new();
    for part in ace_av::cache::split_units(m)
        .map_err(|e| Failure::admission("bridge.units", format!("{e:?}")))?
    {
        let obj = emit::emit_language_unit_elf_with(&part, false).map_err(native_failure)?;
        units.push(append_object(obj, &mut payload)?);
    }
    let support = linux_support::emit_linux_support_object_for(TargetDesc::LINUX_X86_64)
        .map_err(native_failure)?;
    let shim = |symbol: &str, bytes| emit::UnitObject {
        symbol: symbol.into(),
        imports: vec![],
        bytes,
    };
    units.push(append_object(
        shim(config::LINUX_START_TRAMPOLINE, support),
        &mut payload,
    )?);
    let startup = emit::emit_language_wrapper_elf(&symbol, false, false).map_err(native_failure)?;
    let wrapper = append_object(shim(config::START_SYMBOL, startup), &mut payload)?;
    Ok((
        Outcome::Objects {
            entry: symbol,
            units,
            wrapper,
            runtime: NativeRuntime::None,
        },
        payload,
    ))
}

fn spark_objects(module: &MirModule, nonce: u64) -> Result<(Outcome, Vec<u8>), Failure> {
    let mut payload = Vec::new();
    let mut units = Vec::new();
    let (wrapper, needs_text_runtime) =
        ace_native::linux_lang::emit_aarch64_native_objects(module, nonce, |object| {
            units.push(
                append_object(object, &mut payload)
                    .map_err(|e| MnError::Resource("object-bytes", e.message))?,
            );
            Ok(())
        })
        .map_err(native_failure)?;
    let entry = ace_native::symbols::function_symbol(
        &module.owner,
        &module.funcs[module.entry as usize].name,
    );
    let runtime = if needs_text_runtime {
        NativeRuntime::Text
    } else {
        NativeRuntime::None
    };
    Ok((
        Outcome::Objects {
            entry,
            units,
            wrapper: append_object(wrapper, &mut payload)?,
            runtime,
        },
        payload,
    ))
}

fn spark_foreign_objects(
    module: &MirModule,
    foreign: &ace_foreign_contract::manual::AdmittedForeign,
    nonce: u64,
) -> Result<(Outcome, Vec<u8>), Failure> {
    let mut payload = Vec::new();
    let mut units = Vec::new();
    let (wrapper, needs_text_runtime) =
        ace_native::linux_lang::emit_aarch64_foreign_objects(module, foreign, nonce, |object| {
            units.push(
                append_object(object, &mut payload)
                    .map_err(|e| MnError::Resource("object-bytes", e.message))?,
            );
            Ok(())
        })
        .map_err(native_failure)?;
    let entry = ace_native::symbols::function_symbol(
        &module.owner,
        &module.funcs[module.entry as usize].name,
    );
    let runtime = if needs_text_runtime {
        NativeRuntime::Text
    } else {
        NativeRuntime::None
    };
    Ok((
        Outcome::Objects {
            entry,
            units,
            wrapper: append_object(wrapper, &mut payload)?,
            runtime,
        },
        payload,
    ))
}

fn spark_collections_objects(
    loaded: ace_av_core::abc_verify::LoadedModule,
    mode: Mode,
    observe_lifecycle: bool,
    lang_nonce: u64,
    experiment: Option<&AdmittedExperiment>,
) -> Result<(Outcome, Vec<u8>, Option<ExperimentRunReport>), Failure> {
    let target = ace_native::mn_target::TargetDesc::LINUX_AARCH64;
    let hosted = mode == Mode::NativeHostedCollections;
    let (
        stateful,
        has_host_imports,
        unit_entry,
        lang_result_entry,
        entry_symbol,
        units,
        has_sched,
        has_lang_err,
        sched_callees,
    ) = {
        let module = loaded.module();
        let stateful = !module.globals.is_empty() || !module.init.is_empty();
        let has_host_imports = !module.host_imports.is_empty();
        let entry = &module.funcs[module.entry as usize];
        let sig = module.sig_of(entry.sig).expect("verified entry signature");
        let unit_entry = matches!(module.types[sig.result as usize], MirType::Unit);
        let lang_result_entry = lang_nonce != 0
            && matches!(
                module.types[sig.result as usize],
                MirType::Str | MirType::List(_)
            );
        if !sig.params.is_empty()
            || (!unit_entry
                && !lang_result_entry
                && !matches!(
                    module.types[sig.result as usize],
                    MirType::I32 | MirType::Bool | MirType::Char
                ))
        {
            return Err(Failure::admission(
                "bridge.native-entry",
                "startup wrapper requires a zero-argument i32-family or unit entry",
            ));
        }
        let entry_symbol = ace_native::symbols::function_symbol(&module.owner, &entry.name);
        let units = ace_av::cache::split_units(module)
            .map_err(|message| Failure::admission("bridge.native-units", message))?;
        for unit in &units {
            if hosted {
                ace_native::collections_lower::admit_hosted_unit(unit)
            } else {
                ace_native::collections_lower::admit_unit_language(unit)
            }
            .map_err(native_failure)?;
        }
        let has_sched = ace_native::sched::module_has_sched_instructions(module);
        let has_lang_err = has_sched
            || units.iter().any(|u| {
                u.funcs.iter().any(|f| {
                    f.blocks.iter().any(|b| {
                        matches!(
                            b.term,
                            ace_av_core::mir::Terminator::LangFail { .. }
                                | ace_av_core::mir::Terminator::Raise { .. }
                                | ace_av_core::mir::Terminator::Invoke { .. }
                        )
                    })
                })
            });
        let sched_callees: Vec<ace_native::collections_lower::CollSchedCallee> = if has_sched {
            module
                .funcs
                .iter()
                .map(|f| ace_native::collections_lower::CollSchedCallee {
                    symbol: ace_native::symbols::function_symbol(&module.owner, &f.name),
                    arity: module.sig_of(f.sig).map_or(0, |s| s.params.len()),
                })
                .collect()
        } else {
            Vec::new()
        };
        (
            stateful,
            has_host_imports,
            unit_entry,
            lang_result_entry,
            entry_symbol,
            units,
            has_sched,
            has_lang_err,
            sched_callees,
        )
    };
    // PLAN-1488: release whole-program MIR once stateless metadata extraction,
    // unit splitting, and full pre-emission admission complete. Stateful
    // closures retain `loaded` strictly for program-startup wrapper emission.
    let mut loaded = Some(loaded);
    if !stateful {
        drop(loaded.take());
    }
    let total_units = units.len();
    let mut payload = Vec::new();
    let mut objects = Vec::with_capacity(total_units + 4);
    let mut audit = experiment.map(|exp| ace_native::gen1_codegen::Audit::new(&exp.native));
    let mut collection_units =
        Vec::with_capacity(if experiment.is_some() { total_units } else { 0 });
    let mut non_applicable_objects = Vec::new();
    let fn_cache_ctx = if let Some(exp) = experiment {
        if let Some(ref fc_cfg) = exp.config.fn_cache {
            let isa_digest = exp.native.identity().digest();
            let store = crate::fn_cache::FnCacheStore::open(
                fc_cfg,
                exp.config.bridge_blake3.clone(),
                isa_digest.clone(),
                mode,
                exp.config.mir_rules_version.clone(),
            )?;
            Some((
                store,
                fc_cfg.clone(),
                isa_digest,
                exp.config.bridge_blake3.clone(),
                exp.config.mir_rules_version.clone(),
            ))
        } else {
            None
        }
    } else {
        None
    };
    let mut fc_lookups = 0usize;
    let mut fc_hits = 0usize;
    let mut fc_misses = 0usize;
    let mut fc_corrupt = 0usize;
    let mut fc_published = 0usize;
    let mut fc_protected = BTreeSet::new();
    let mut parallel_witness: Option<crate::parallel::ParallelWitness> = None;

    if let Some((exp, threads)) = experiment.and_then(|e| e.config.parallel_threads.map(|t| (e, t)))
    {
        // PLAN-1489 + PLAN-1586: bounded parallel emission on isolated experimental path.
        // When `threads > 1` and `fn_cache` is enabled on >= 16 units, parallelize
        // read-only layout admission + unit key derivation + full disk ELF/BLAKE3
        // verification across `threads` workers while preserving deterministic
        // unit ordering, exact hit/miss/corrupt counters, and min-index error order.
        let mut tasks = Vec::with_capacity(total_units);
        let mut next_emit_ordinal = 0usize;
        if let Some((ref store, ref fc_cfg, ref isa_digest, ref bridge_b3, ref mir_rules)) =
            fn_cache_ctx
        {
            if threads > 1 && total_units >= 16 {
                enum PreItem {
                    Hit {
                        key: String,
                        obj: ace_native::emit::UnitObject,
                    },
                    Miss {
                        unit: ace_av_core::mir::MirModule,
                        key: String,
                        sym: String,
                        was_corrupt: bool,
                    },
                }
                let n_workers = threads.min(total_units);
                let chunk_sz = total_units.div_ceil(n_workers);
                let mut indexed_units: Vec<Option<ace_av_core::mir::MirModule>> =
                    units.into_iter().map(Some).collect();
                let mut results: Vec<Option<Result<PreItem, Failure>>> =
                    (0..total_units).map(|_| None).collect();
                let sched_ref = &sched_callees;
                std::thread::scope(|s| {
                    let mut u_rest = indexed_units.as_mut_slice();
                    let mut r_rest = results.as_mut_slice();
                    while !u_rest.is_empty() {
                        let take = chunk_sz.min(u_rest.len());
                        let (u_chunk, u_tail) = u_rest.split_at_mut(take);
                        let (r_chunk, r_tail) = r_rest.split_at_mut(take);
                        u_rest = u_tail;
                        r_rest = r_tail;
                        s.spawn(move || {
                            for (u_slot, r_slot) in u_chunk.iter_mut().zip(r_chunk.iter_mut()) {
                                let unit = u_slot.take().expect("unit present");
                                let res = (|| -> Result<PreItem, Failure> {
                                    let layouts = if hosted {
                                        ace_native::collections_lower::admit_hosted_unit_language_layouts(&unit)
                                    } else {
                                        ace_native::collections_lower::admit_ordinary_unit_language_layouts(&unit)
                                    }
                                    .map_err(native_failure)?;
                                    let sym = ace_native::symbols::function_symbol(
                                        &unit.owner,
                                        &unit.funcs[0].name,
                                    );
                                    let exp_imports = crate::fn_cache::expected_unit_imports(&unit)?;
                                    let key = crate::fn_cache::derive_unit_key(
                                        &unit,
                                        &sym,
                                        &layouts,
                                        mode,
                                        isa_digest,
                                        bridge_b3,
                                        mir_rules,
                                        has_lang_err,
                                        sched_ref,
                                    )?;
                                    let (cached, was_corrupt) =
                                        store.lookup_verified(&key, &sym, &exp_imports)?;
                                    if let Some(obj) = cached {
                                        drop(unit);
                                        Ok(PreItem::Hit { key, obj })
                                    } else {
                                        Ok(PreItem::Miss {
                                            unit,
                                            key,
                                            sym,
                                            was_corrupt,
                                        })
                                    }
                                })();
                                *r_slot = Some(res);
                            }
                        });
                    }
                });
                for slot in results {
                    match slot.expect("result slot filled")? {
                        PreItem::Hit { key, obj } => {
                            fc_protected.insert(key);
                            fc_lookups += 1;
                            fc_hits += 1;
                            tasks.push(crate::parallel::ParallelTask::Cached((obj, None, None)));
                        }
                        PreItem::Miss {
                            unit,
                            key,
                            sym,
                            was_corrupt,
                        } => {
                            fc_protected.insert(key.clone());
                            fc_lookups += 1;
                            if was_corrupt {
                                fc_corrupt += 1;
                            }
                            if fc_cfg.forbid_emit {
                                return Err(Failure::admission(
                                    "bridge.fn-cache-forbid-emit",
                                    format!(
                                        "function cache miss for `{sym}` while forbid_emit is active"
                                    ),
                                ));
                            }
                            fc_misses += 1;
                            let emit_ord = next_emit_ordinal;
                            next_emit_ordinal += 1;
                            tasks.push(crate::parallel::ParallelTask::Emit((
                                unit,
                                Some(key),
                                emit_ord,
                            )));
                        }
                    }
                }
            } else {
                for unit in units {
                    let layouts = if hosted {
                        ace_native::collections_lower::admit_hosted_unit_language_layouts(&unit)
                    } else {
                        ace_native::collections_lower::admit_ordinary_unit_language_layouts(&unit)
                    }
                    .map_err(native_failure)?;
                    let sym =
                        ace_native::symbols::function_symbol(&unit.owner, &unit.funcs[0].name);
                    let exp_imports = crate::fn_cache::expected_unit_imports(&unit)?;
                    let key = crate::fn_cache::derive_unit_key(
                        &unit,
                        &sym,
                        &layouts,
                        mode,
                        isa_digest,
                        bridge_b3,
                        mir_rules,
                        has_lang_err,
                        &sched_callees,
                    )?;
                    fc_protected.insert(key.clone());
                    fc_lookups += 1;
                    let (cached, was_corrupt) = store.lookup_verified(&key, &sym, &exp_imports)?;
                    if was_corrupt {
                        fc_corrupt += 1;
                    }
                    if let Some(hit_obj) = cached {
                        fc_hits += 1;
                        drop(unit);
                        tasks.push(crate::parallel::ParallelTask::Cached((hit_obj, None, None)));
                    } else {
                        if fc_cfg.forbid_emit {
                            return Err(Failure::admission(
                                "bridge.fn-cache-forbid-emit",
                                format!(
                                    "function cache miss for `{sym}` while forbid_emit is active"
                                ),
                            ));
                        }
                        fc_misses += 1;
                        let emit_ord = next_emit_ordinal;
                        next_emit_ordinal += 1;
                        tasks.push(crate::parallel::ParallelTask::Emit((
                            unit,
                            Some(key),
                            emit_ord,
                        )));
                    }
                }
            }
        } else {
            for unit in units {
                let emit_ord = next_emit_ordinal;
                next_emit_ordinal += 1;
                tasks.push(crate::parallel::ParallelTask::Emit((unit, None, emit_ord)));
            }
        }
        let sched_ref = &sched_callees;
        let native_cfg = &exp.native;
        let has_fn_cache = fn_cache_ctx.is_some();
        let pw = crate::parallel::run_bounded_parallel(
            tasks,
            crate::parallel::ParallelConfig::new(threads),
            |(obj, _, _)| obj.bytes.len(),
            |_idx, (unit, cache_key, emit_ord)| {
                let mut unit_audit =
                    ace_native::gen1_codegen::Audit::for_unit(native_cfg, emit_ord);
                let emitted = if hosted {
                    ace_native::collections_lower::emit_hosted_unit_elf_for_target_audited(
                        target,
                        &unit,
                        has_lang_err,
                        sched_ref,
                        &mut unit_audit,
                    )
                } else {
                    ace_native::collections_lower::emit_unit_elf_language_with_sched_for_target_audited(
                        target,
                        &unit,
                        has_lang_err,
                        sched_ref,
                        &mut unit_audit,
                    )
                }
                .map_err(native_failure)?;
                drop(unit);
                let verified = unit_audit.into_verified_unit().map_err(native_failure)?;
                Ok::<_, Failure>((emitted, cache_key, Some(verified)))
            },
            |_idx, (object, cache_key, verified_isa), was_cached| {
                if let Some(verified) = verified_isa {
                    audit
                        .as_mut()
                        .expect("parallel experiment requires coordinator audit")
                        .record_verified_unit(verified);
                }
                if let (Some((ref store, ..)), Some(ref key)) = (&fn_cache_ctx, &cache_key) {
                    if store.publish(key, &object)? {
                        fc_published += 1;
                    }
                }
                let appended = append_object(object, &mut payload)?;
                let unit_cache_hit = has_fn_cache.then_some(was_cached);
                collection_units.push(ObjectWitness {
                    symbol: appended.symbol.clone(),
                    len: appended.len,
                    blake3: blake3::Hash::from(appended.hash).to_hex().to_string(),
                    cache_hit: unit_cache_hit,
                });
                objects.push(appended);
                Ok(())
            },
        )?;
        parallel_witness = Some(pw);
    } else {
        for unit in units {
            let mut unit_cache_hit: Option<bool> = None;
            let object = if let Some((
                ref store,
                ref fc_cfg,
                ref isa_digest,
                ref bridge_b3,
                ref mir_rules,
            )) = fn_cache_ctx
            {
                // Enforce full second-pass layout admission BEFORE cache lookup!
                let layouts = if hosted {
                    ace_native::collections_lower::admit_hosted_unit_language_layouts(&unit)
                } else {
                    ace_native::collections_lower::admit_ordinary_unit_language_layouts(&unit)
                }
                .map_err(native_failure)?;
                let sym = ace_native::symbols::function_symbol(&unit.owner, &unit.funcs[0].name);
                let exp_imports = crate::fn_cache::expected_unit_imports(&unit)?;
                let key = crate::fn_cache::derive_unit_key(
                    &unit,
                    &sym,
                    &layouts,
                    mode,
                    isa_digest,
                    bridge_b3,
                    mir_rules,
                    has_lang_err,
                    &sched_callees,
                )?;
                fc_protected.insert(key.clone());
                fc_lookups += 1;
                let (cached, was_corrupt) = store.lookup_verified(&key, &sym, &exp_imports)?;
                if was_corrupt {
                    fc_corrupt += 1;
                }
                if let Some(hit_obj) = cached {
                    fc_hits += 1;
                    unit_cache_hit = Some(true);
                    hit_obj
                } else {
                    if fc_cfg.forbid_emit {
                        return Err(Failure::admission(
                            "bridge.fn-cache-forbid-emit",
                            format!("function cache miss for `{sym}` while forbid_emit is active"),
                        ));
                    }
                    fc_misses += 1;
                    unit_cache_hit = Some(false);
                    let audit = audit.as_mut().expect("fn_cache requires experiment audit");
                    let emitted = if hosted {
                    ace_native::collections_lower::emit_hosted_unit_elf_for_target_audited(
                        target,
                        &unit,
                        has_lang_err,
                        &sched_callees,
                        audit,
                    )
                } else {
                    ace_native::collections_lower::emit_unit_elf_language_with_sched_for_target_audited(
                        target,
                        &unit,
                        has_lang_err,
                        &sched_callees,
                        audit,
                    )
                }
                .map_err(native_failure)?;
                    if store.publish(&key, &emitted)? {
                        fc_published += 1;
                    }
                    emitted
                }
            } else if let Some(audit) = audit.as_mut() {
                if hosted {
                ace_native::collections_lower::emit_hosted_unit_elf_for_target_audited(
                    target,
                    &unit,
                    has_lang_err,
                    &sched_callees,
                    audit,
                )
            } else {
                ace_native::collections_lower::emit_unit_elf_language_with_sched_for_target_audited(
                    target,
                    &unit,
                    has_lang_err,
                    &sched_callees,
                    audit,
                )
            }
            .map_err(native_failure)?
            } else if hosted {
                ace_native::collections_lower::emit_hosted_unit_elf_for_target(
                    target,
                    &unit,
                    has_lang_err,
                    &sched_callees,
                )
                .map_err(native_failure)?
            } else {
                ace_native::collections_lower::emit_unit_elf_language_with_sched_for_target(
                    target,
                    &unit,
                    has_lang_err,
                    &sched_callees,
                )
                .map_err(native_failure)?
            };
            // PLAN-1488: release consumed unit MIR before appending object bytes.
            drop(unit);
            let appended = append_object(object, &mut payload)?;
            if experiment.is_some() {
                collection_units.push(ObjectWitness {
                    symbol: appended.symbol.clone(),
                    len: appended.len,
                    blake3: blake3::Hash::from(appended.hash).to_hex().to_string(),
                    cache_hit: unit_cache_hit,
                });
            }
            objects.push(appended);
        }
    }
    let fn_cache_witness = if let Some((ref store, ref fc_cfg, _, _, _)) = fn_cache_ctx {
        let (evicted, cache_bytes_after) = store.enforce_budget(&fc_protected);
        Some(crate::fn_cache::FnCacheWitness {
            domain: String::from_utf8_lossy(crate::fn_cache::FN_CACHE_DOMAIN).into_owned(),
            cache_dir: fc_cfg.cache_dir.clone(),
            max_bytes: fc_cfg.max_bytes,
            forbid_emit: fc_cfg.forbid_emit,
            total_units,
            eligible_units: total_units,
            lookups: fc_lookups,
            hits: fc_hits,
            misses: fc_misses,
            corrupt_refused: fc_corrupt,
            emitted_units: fc_misses,
            published: fc_published,
            evicted,
            cache_bytes_after,
        })
    } else {
        None
    };
    let readback = audit
        .map(|a| {
            if let Some(ref w) = fn_cache_witness {
                a.finish_allow_zero(w.emitted_units).map_err(native_failure)
            } else {
                a.finish(total_units).map_err(native_failure)
            }
        })
        .transpose()?;
    let support =
        ace_native::linux_support::emit_linux_support_object_for(target).map_err(native_failure)?;
    let support_obj = append_object(
        emit::UnitObject {
            symbol: ace_native::config::LINUX_START_TRAMPOLINE.into(),
            imports: Vec::new(),
            bytes: support,
        },
        &mut payload,
    )?;
    if experiment.is_some() {
        non_applicable_objects.push(NonApplicableObjectWitness {
            symbol: support_obj.symbol.clone(),
            role: "linux_support".into(),
            len: support_obj.len,
            blake3: blake3::Hash::from(support_obj.hash).to_hex().to_string(),
        });
    }
    objects.push(support_obj);
    if hosted && has_host_imports {
        let shim = ace_native::platform_io_linux::emit_hosted_platform_shim_elf_for(target)
            .map_err(native_failure)?;
        let shim_obj = append_object(
            emit::UnitObject {
                symbol: "mn-platform-shim-elf".into(),
                imports: Vec::new(),
                bytes: shim,
            },
            &mut payload,
        )?;
        if experiment.is_some() {
            non_applicable_objects.push(NonApplicableObjectWitness {
                symbol: shim_obj.symbol.clone(),
                role: "platform_shim".into(),
                len: shim_obj.len,
                blake3: blake3::Hash::from(shim_obj.hash).to_hex().to_string(),
            });
        }
        objects.push(shim_obj);
    }
    if has_lang_err {
        let shim = ace_native::console::emit_lang_error_shim_elf_for(target, false, lang_nonce)
            .map_err(native_failure)?;
        let shim_obj = append_object(
            emit::UnitObject {
                symbol: "mn-lang-error-shim-elf".into(),
                imports: Vec::new(),
                bytes: shim,
            },
            &mut payload,
        )?;
        if experiment.is_some() {
            non_applicable_objects.push(NonApplicableObjectWitness {
                symbol: shim_obj.symbol.clone(),
                role: "lang_error_shim".into(),
                len: shim_obj.len,
                blake3: blake3::Hash::from(shim_obj.hash).to_hex().to_string(),
            });
        }
        objects.push(shim_obj);
    }
    let report_wide_exit = lang_nonce != 0 && !unit_entry && !lang_result_entry;
    if report_wide_exit {
        let shim = ace_native::console::emit_lang_exit_shim_elf_for(target, lang_nonce)
            .map_err(native_failure)?;
        let shim_obj = append_object(
            emit::UnitObject {
                symbol: "mn-lang-exit-shim-elf".into(),
                imports: Vec::new(),
                bytes: shim,
            },
            &mut payload,
        )?;
        if experiment.is_some() {
            non_applicable_objects.push(NonApplicableObjectWitness {
                symbol: shim_obj.symbol.clone(),
                role: "lang_exit_shim".into(),
                len: shim_obj.len,
                blake3: blake3::Hash::from(shim_obj.hash).to_hex().to_string(),
            });
        }
        objects.push(shim_obj);
    }
    let knobs = ace_native::collections_lower::WrapperKnobs {
        observe: observe_lifecycle,
        quiet_text: !observe_lifecycle,
        bind_platform_ledger: hosted && has_host_imports,
        lang_error: has_lang_err,
        lang_nonce,
        sched_drain: has_sched,
        ..Default::default()
    };
    let exit_mode = if lang_result_entry {
        ace_native::collections_lower::ExitMode::DynAuto
    } else {
        ace_native::collections_lower::ExitMode::Cell
    };
    // PLAN-1504 (M7 C1): align hosted guest cap with the existing 2048 MiB
    // managed arena & `collections-runtime::mn_coll_set_hosted_caps` clamp
    // (non-hosted modes keep `None` -> 8 MiB guest / 32 MiB managed).
    let hosted_caps = hosted.then_some((2048 << 20, 2048 << 20));
    let wrapper_bytes = if stateful {
        let loaded_mod = loaded
            .as_ref()
            .expect("stateful closure retains loaded module for program wrapper");
        ace_native::collections_lower::emit_program_wrapper_hosted_mode_for(
            target,
            loaded_mod.module(),
            &knobs,
            hosted_caps,
            exit_mode,
            report_wide_exit,
        )
    } else {
        ace_native::collections_lower::emit_wrapper_elf_hosted_mode_for(
            target,
            &entry_symbol,
            &knobs,
            hosted_caps,
            exit_mode,
            report_wide_exit,
        )
    }
    .map_err(native_failure)?;
    drop(loaded);
    let wrapper = append_object(
        emit::UnitObject {
            symbol: ace_native::config::START_SYMBOL.into(),
            imports: Vec::new(),
            bytes: wrapper_bytes,
        },
        &mut payload,
    )?;
    let wrapper_witness = experiment.map(|_| ObjectWitness {
        symbol: wrapper.symbol.clone(),
        len: wrapper.len,
        blake3: blake3::Hash::from(wrapper.hash).to_hex().to_string(),
        cache_hit: None,
    });
    let report = readback.map(|rb| ExperimentRunReport {
        readback: rb,
        collection_units,
        non_applicable_objects,
        wrapper: wrapper_witness.expect("wrapper witness"),
        runtime: NativeRuntime::Collections,
        fn_cache: fn_cache_witness,
        parallel: parallel_witness,
    });
    Ok((
        Outcome::Objects {
            entry: entry_symbol,
            units: objects,
            wrapper,
            runtime: NativeRuntime::Collections,
        },
        payload,
        report,
    ))
}

fn native_objects(
    module: &MirModule,
    mode: Mode,
    foreign: Option<&ace_foreign_contract::manual::AdmittedForeign>,
    observe_lifecycle: bool,
    lang_nonce: u64,
) -> Result<(Outcome, Vec<u8>), Failure> {
    let collections = matches!(
        mode,
        Mode::NativeCollections | Mode::NativeHostedCollections
    );
    let stateful = !module.globals.is_empty() || !module.init.is_empty();
    if stateful && !collections {
        emit::admit_program_startup(module).map_err(native_failure)?;
    }
    let entry = &module.funcs[module.entry as usize];
    let sig = module.sig_of(entry.sig).expect("verified entry signature");
    let unit_entry = collections && matches!(module.types[sig.result as usize], MirType::Unit);
    let lang_result_entry = collections
        && lang_nonce != 0
        && matches!(
            module.types[sig.result as usize],
            MirType::Str | MirType::List(_)
        );
    if !sig.params.is_empty()
        || (!unit_entry
            && !lang_result_entry
            && !matches!(
                module.types[sig.result as usize],
                MirType::I32 | MirType::Bool | MirType::Char
            ))
    {
        return Err(Failure::admission(
            "bridge.native-entry",
            "startup wrapper requires a zero-argument i32-family entry",
        ));
    }
    let entry = ace_native::symbols::function_symbol(&module.owner, &entry.name);
    let units = ace_av::cache::split_units(module)
        .map_err(|message| Failure::admission("bridge.native-units", message))?;
    if foreign.is_none() {
        for unit in &units {
            (if mode == Mode::NativeHostedCollections {
                ace_native::collections_lower::admit_hosted_unit(unit)
            } else if collections {
                ace_native::collections_lower::admit_unit_language(unit)
            } else {
                emit::admit_unit(unit)
            })
            .map_err(native_failure)?;
        }
    }
    let has_sched = ace_native::sched::module_has_sched_instructions(module);
    let has_lang_err = has_sched
        || units.iter().any(|u| {
            u.funcs.iter().any(|f| {
                f.blocks.iter().any(|b| {
                    matches!(
                        b.term,
                        ace_av_core::mir::Terminator::LangFail { .. }
                            | ace_av_core::mir::Terminator::Raise { .. }
                            | ace_av_core::mir::Terminator::Invoke { .. }
                    )
                })
            })
        });
    let sched_callees: Vec<ace_native::collections_lower::CollSchedCallee> = if has_sched {
        module
            .funcs
            .iter()
            .map(|f| ace_native::collections_lower::CollSchedCallee {
                symbol: ace_native::symbols::function_symbol(&module.owner, &f.name),
                arity: module.sig_of(f.sig).map_or(0, |s| s.params.len()),
            })
            .collect()
    } else {
        Vec::new()
    };
    let mut payload = Vec::new();
    let mut objects = Vec::with_capacity(units.len());
    for unit in &units {
        let object = if let Some(foreign) = foreign {
            emit::emit_foreign_unit_coff(unit, foreign)
        } else if mode == Mode::NativeHostedCollections {
            ace_native::collections_lower::emit_hosted_unit_coff_language_with_sched(
                unit,
                has_lang_err,
                &sched_callees,
            )
        } else if collections {
            ace_native::collections_lower::emit_unit_coff_language_with_sched(
                unit,
                has_lang_err,
                &sched_callees,
            )
        } else if stateful {
            emit::emit_program_unit_coff(unit)
        } else {
            emit::emit_unit_coff(unit)
        }
        .map_err(native_failure)?;
        objects.push(append_object(object, &mut payload)?);
    }
    if mode == Mode::NativeHostedCollections && !module.host_imports.is_empty() {
        let shim =
            ace_native::platform_io::emit_hosted_platform_shim_coff().map_err(native_failure)?;
        objects.push(append_object(
            emit::UnitObject {
                symbol: "mn-platform-shim".into(),
                imports: Vec::new(),
                bytes: shim,
            },
            &mut payload,
        )?);
    }
    if collections && has_lang_err {
        let shim = ace_native::console::emit_lang_error_shim_coff(false, lang_nonce)
            .map_err(native_failure)?;
        objects.push(append_object(
            emit::UnitObject {
                symbol: "mn-lang-error-shim".into(),
                imports: Vec::new(),
                bytes: shim,
            },
            &mut payload,
        )?);
    }
    let knobs = ace_native::collections_lower::WrapperKnobs {
        observe: observe_lifecycle,
        // The resource summary the PLAN-919 decoder reads is text tracing.
        quiet_text: !observe_lifecycle,
        bind_platform_ledger: mode == Mode::NativeHostedCollections
            && !module.host_imports.is_empty(),
        lang_error: collections && has_lang_err,
        lang_nonce,
        sched_drain: collections && has_sched,
        ..Default::default()
    };
    let exit_mode = if lang_result_entry {
        ace_native::collections_lower::ExitMode::DynAuto
    } else {
        ace_native::collections_lower::ExitMode::Cell
    };
    // PLAN-1504 (M7 C1): align hosted guest cap with the existing 2048 MiB
    // managed arena & `collections-runtime::mn_coll_set_hosted_caps` clamp.
    let hosted_caps = (mode == Mode::NativeHostedCollections).then_some((2048 << 20, 2048 << 20));
    let wrapper = append_object(
        emit::UnitObject {
            symbol: ace_native::config::START_SYMBOL.into(),
            imports: Vec::new(),
            bytes: if collections && stateful {
                ace_native::collections_lower::emit_program_wrapper_coff_hosted_mode(
                    module,
                    &knobs,
                    hosted_caps,
                    exit_mode,
                )
            } else if collections {
                ace_native::collections_lower::emit_wrapper_coff_hosted_mode(
                    &entry,
                    &knobs,
                    hosted_caps,
                    exit_mode,
                )
            } else if stateful {
                emit::emit_program_wrapper_coff(module)
            } else {
                emit::emit_wrapper_coff(&entry)
            }
            .map_err(native_failure)?,
        },
        &mut payload,
    )?;
    let runtime = if collections {
        NativeRuntime::Collections
    } else if module
        .capabilities
        .iter()
        .any(|cap| cap == TEXT_RUNTIME_CAPABILITY)
    {
        NativeRuntime::Text
    } else {
        NativeRuntime::None
    };
    Ok((
        Outcome::Objects {
            entry,
            units: objects,
            wrapper,
            runtime,
        },
        payload,
    ))
}

fn native_scheduler(module: &MirModule) -> Result<(Outcome, Vec<u8>), Failure> {
    if !module.globals.is_empty() || !module.init.is_empty() {
        return Err(Failure::admission(
            "bridge.scheduler-program-state",
            "scheduler ABI needs a program-owned cell provider",
        ));
    }
    let entry = &module.funcs[module.entry as usize].name;
    let program =
        ace_native::sched::emit_sched_service_objects(module, entry).map_err(native_failure)?;
    let mut payload = Vec::new();
    let units = program
        .units
        .into_iter()
        .map(|unit| append_object(unit, &mut payload))
        .collect::<Result<Vec<_>, _>>()?;
    let wrapper = append_object(
        emit::UnitObject {
            symbol: ace_native::config::START_SYMBOL.into(),
            imports: Vec::new(),
            bytes: program.wrapper,
        },
        &mut payload,
    )?;
    Ok((
        Outcome::Objects {
            entry: program.entry_symbol,
            units,
            wrapper,
            runtime: NativeRuntime::Scheduler,
        },
        payload,
    ))
}

fn ct_program(
    module: &MirModule,
    limits: ExecLimits,
) -> Result<(ExecOutcome, ace_av_core::ExecTrace), Failure> {
    let started = Instant::now();
    let units = ace_av::cache::split_units(module)
        .map_err(|message| Failure::admission("bridge.ct-units", message))?;
    let mut code = Vec::with_capacity(units.len());
    for unit in units {
        if started.elapsed() >= limits.wall {
            return Err(Failure::resource(
                "bridge.deadline",
                "CT function admission exhausted the execution budget",
            ));
        }
        let wire = ace_av_core::encode_abc(&unit).map_err(abc_decode_failure)?;
        let mut decoded = decode_abc(&wire.to_flat()).map_err(abc_decode_failure)?;
        decoded.module.globals = unit.globals;
        let loaded =
            ace_av_core::verify_abc(decoded, &module.owner).map_err(abc_admission_failure)?;
        let function = ace_av_core::FunctionCode::admit_unit(loaded, 0)
            .map_err(|message| Failure::admission("bridge.ct-function", message))?;
        code.push(Arc::new(function));
    }
    let init_names = module
        .init
        .iter()
        .map(|&index| module.funcs[index as usize].name.clone())
        .collect::<Vec<_>>();
    let span_maps = vec![Default::default(); code.len()];
    let entry = &module.funcs[module.entry as usize].name;
    let program = ace_av_core::ProgramSnapshot::link_with_checked_globals(
        code,
        entry,
        0,
        span_maps,
        module,
        &init_names,
    )
    .map_err(|message| Failure::admission("bridge.ct-program", message))?;
    let wall = limits.wall.saturating_sub(started.elapsed());
    if wall.is_zero() {
        return Err(Failure::resource(
            "bridge.deadline",
            "CT program linking exhausted the execution budget",
        ));
    }
    Ok(ace_av_core::execute_program(
        &program,
        &ExecLimits { wall, ..limits },
        &CancelFlag::default(),
    ))
}

fn ct(
    loaded: &ace_av_core::LoadedModule,
    wall: Duration,
    mut provider: Option<Provider>,
) -> Result<(Outcome, Vec<u8>), Failure> {
    let limits = ExecLimits {
        wall: wall.min(ExecLimits::default().wall),
        ..Default::default()
    };
    let module = loaded.module();
    let (outcome, trace) = if let Some(provider) = provider.as_mut() {
        ace_av_core::av::execute_foreign(
            loaded,
            &limits,
            &CancelFlag::default(),
            &mut provider.stubs,
        )
        .map_err(|error| {
            Failure::admission(
                "bridge.foreign-execution",
                format!("{}: {}", error.code, error.message),
            )
        })?
    } else if module.globals.is_empty() && module.init.is_empty() {
        ace_av_core::execute(loaded, &limits, &CancelFlag::default())
    } else {
        ct_program(module, limits)?
    };
    match outcome {
        ExecOutcome::Success { value, steps } => {
            let (value, bytes) = portable(value)?;
            let live_text = trace.arena.as_ref().map_or(0, |arena| arena.live()) as u64;
            if live_text != 0 || trace.frames_remaining != 0 {
                return Err(Failure::tool(
                    "bridge.ct-ownership",
                    "AV left live resources after the result was copied",
                ));
            }
            let facts = CtFacts {
                steps,
                peak_slot_bytes: trace.peak_slot_bytes,
                root_frames: trace.root_frame_commits,
                live_text,
                foreign_calls: provider
                    .as_ref()
                    .map_or(0, |provider| provider.stubs.callee_count()),
                read_set: provider
                    .into_iter()
                    .map(|provider| provider.identity)
                    .collect(),
            };
            Ok((Outcome::Value { value, facts }, bytes))
        }
        ExecOutcome::Trap { kind, span } => Err(Failure {
            kind: FailureKind::Language,
            code: kind.code().into(),
            message: kind.code().into(),
            span: span.map(SourceSpan::from),
        }),
        ExecOutcome::Error { message, span } => Err(Failure {
            kind: FailureKind::Language,
            code: "bridge.ct-error".into(),
            message,
            span: span.map(SourceSpan::from),
        }),
        ExecOutcome::Resource { kind, message } => Err(Failure::resource(kind.code(), message)),
        ExecOutcome::Cancelled => Err(Failure::new(
            FailureKind::Cancelled,
            "bridge.ct-cancelled",
            "AV cancelled",
        )),
        ExecOutcome::Infra(message) => Err(Failure::tool("bridge.ct-infrastructure", message)),
        ExecOutcome::Exit { .. } => Err(Failure::tool(
            "bridge.ct-exit",
            "AV attempted exit without a process capability",
        )),
    }
}

fn portable(value: AvValue) -> Result<(Value, Vec<u8>), Failure> {
    let value = match value {
        AvValue::I32(v) => Value::I32(v),
        AvValue::I64(v) => Value::I64(v),
        AvValue::U64(v) => Value::U64(v),
        AvValue::I8(v) => Value::I8(v),
        AvValue::U8(v) => Value::U8(v),
        AvValue::U32(v) => Value::U32(v),
        AvValue::F32(v) => Value::F32Bits(v.to_bits()),
        AvValue::F64(v) => Value::F64Bits(v.to_bits()),
        AvValue::Bool(v) => Value::Bool(v),
        AvValue::Char(v) => Value::Char(v),
        AvValue::Nil => Value::Nil,
        AvValue::Unit => Value::Unit,
        AvValue::Str(v) => {
            let bytes = v.bytes();
            if bytes.len() > RESPONSE_CAP {
                return Err(Failure::resource(
                    "bridge.ct-value-size",
                    "text result exceeds the output budget",
                ));
            }
            return Ok((
                Value::Text {
                    len: bytes.len() as u32,
                },
                bytes.to_vec(),
            ));
        }
        _ => {
            return Err(Failure::admission(
                "bridge.ct-value-type",
                format!(
                    "{} is not a portable compile-time result",
                    value.type_name()
                ),
            ))
        }
    };
    Ok((value, Vec::new()))
}

#[cfg(test)]
std::thread_local! {
    pub(crate) static EXECUTION_ENTRIES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

#[cfg(test)]
mod object_budget_boundary_tests {
    use super::*;

    fn dummy_obj(symbol: &str, len: usize) -> emit::UnitObject {
        emit::UnitObject {
            symbol: symbol.into(),
            imports: Vec::new(),
            bytes: vec![0x5a; len],
        }
    }

    #[test]
    fn append_object_enforces_exact_single_object_and_response_cap_boundaries() {
        let started = Instant::now();
        let max_obj = ace_native::config::MAX_COFF_BYTES;

        // Single-object boundary: -1, =, +1 B around MAX_COFF_BYTES (16 MiB).
        let mut p_minus = Vec::new();
        let o_minus = append_object(dummy_obj("m1", max_obj - 1), &mut p_minus).unwrap();
        assert_eq!(o_minus.len as usize, max_obj - 1);
        assert_eq!(p_minus.len(), max_obj - 1);
        drop(p_minus);

        let mut p_eq = Vec::new();
        let o_eq = append_object(dummy_obj("eq", max_obj), &mut p_eq).unwrap();
        assert_eq!(o_eq.len as usize, max_obj);
        assert_eq!(p_eq.len(), max_obj);
        drop(p_eq);

        let mut p_plus = Vec::new();
        let err_single = append_object(dummy_obj("p1", max_obj + 1), &mut p_plus).unwrap_err();
        assert_eq!(err_single.kind, FailureKind::Resource);
        assert_eq!(err_single.code, "bridge.object-bytes");
        assert!(p_plus.is_empty());

        // Aggregate RESPONSE_CAP boundary: -1, =, +1 B across multiple legal objects.
        let mut agg = vec![0u8; RESPONSE_CAP - 16];
        let o_agg_m1 = append_object(dummy_obj("agg_m1", 15), &mut agg).unwrap();
        assert_eq!(o_agg_m1.len, 15);
        assert_eq!(agg.len(), RESPONSE_CAP - 1);

        let o_agg_eq = append_object(dummy_obj("agg_eq", 1), &mut agg).unwrap();
        assert_eq!(o_agg_eq.len, 1);
        assert_eq!(agg.len(), RESPONSE_CAP);

        let err_agg = append_object(dummy_obj("agg_p1", 1), &mut agg).unwrap_err();
        assert_eq!(err_agg.kind, FailureKind::Resource);
        assert_eq!(err_agg.code, "bridge.object-bytes");
        assert_eq!(agg.len(), RESPONSE_CAP);

        eprintln!(
            "append_object_enforces_exact_single_object_and_response_cap_boundaries {:?}",
            started.elapsed()
        );
    }
}
