//! CLIF assembly and COFF emission for MIR units (contract-decision §2/§5):
//! one relocatable object per function unit, external symbols per the
//! logical scheme, imports resolved at link time by the A10' manifest.
//! The target triple is the FROZEN `x86_64-pc-windows-msvc` — never the
//! host triple silently.

use crate::config::*;
use crate::lower;
use crate::mn_target::{ObjectFormat, TargetDesc};
use crate::symbols;
use crate::MnError;
use ace_av_core::contract::{AV_DATA_PROFILE, AV_OWNED_PROFILE, AV_PROFILE};
use ace_av_core::mir::{MirModule, MirType};
use cranelift_codegen::ir::{self, AbiParam, InstBuilder, Signature};
use cranelift_codegen::isa::CallConv;
use cranelift_codegen::settings::Configurable;
use cranelift_module::{default_libcall_names, Linkage, Module};
use cranelift_object::{ObjectBuilder, ObjectModule};
use target_lexicon::Triple;

pub(crate) const WINCALL: CallConv = CallConv::WindowsFastcall;

fn triple() -> Result<Triple, MnError> {
    MN_TARGET
        .parse::<Triple>()
        .map_err(|e| MnError::Infra(format!("frozen target triple rejected: {e:?}")))
}

pub(crate) fn make_isa() -> Result<cranelift_codegen::isa::OwnedTargetIsa, MnError> {
    make_isa_for(crate::mn_target::MnOsTarget::WinMsvc)
}

pub(crate) fn make_isa_speed() -> Result<cranelift_codegen::isa::OwnedTargetIsa, MnError> {
    make_isa_for_level(crate::mn_target::MnOsTarget::WinMsvc, "speed")
}

/// PLAN-1040: ISA selection per admitted target — the frozen Windows
/// constants for `WinMsvc`, the frozen Linux triple for `LinuxGnu`
/// (`cranelift-object` then emits ELF64 instead of COFF). Never the host
/// triple silently; flags stay the frozen contract pair.
pub fn make_isa_for(
    target: crate::mn_target::MnOsTarget,
) -> Result<cranelift_codegen::isa::OwnedTargetIsa, MnError> {
    make_isa_for_level(target, "none")
}

/// PLAN-1385: the ISA of an explicit checked target, behind the same frozen
/// flags. The requested target must admit objects before any ISA lookup.
pub fn make_isa_for_target(
    target: crate::mn_target::TargetDesc,
) -> Result<cranelift_codegen::isa::OwnedTargetIsa, MnError> {
    make_isa_for_desc(target, "none")
}

/// Hosted-compiler speed ISA for an explicit checked target (Linux AArch64
/// counterpart of `make_isa_speed`).
pub(crate) fn make_isa_for_target_speed(
    target: crate::mn_target::TargetDesc,
) -> Result<cranelift_codegen::isa::OwnedTargetIsa, MnError> {
    make_isa_for_desc(target, "speed")
}

fn make_isa_for_level(
    target: crate::mn_target::MnOsTarget,
    opt_level: &str,
) -> Result<cranelift_codegen::isa::OwnedTargetIsa, MnError> {
    make_isa_for_desc(crate::mn_target::TargetDesc::for_target(target), opt_level)
}

fn make_isa_for_desc(
    target: crate::mn_target::TargetDesc,
    opt_level: &str,
) -> Result<cranelift_codegen::isa::OwnedTargetIsa, MnError> {
    make_isa_for_settings(target, opt_level, None)
}

/// The Gen1 function route sets an explicit allocator. Existing routes keep
/// the backend default and the same target admission before ISA lookup.
pub(crate) fn make_isa_for_settings(
    target: TargetDesc,
    opt_level: &str,
    algorithm: Option<&str>,
) -> Result<cranelift_codegen::isa::OwnedTargetIsa, MnError> {
    configured_isa(target, opt_level, algorithm, false)
}

/// Optimized Windows x64 target shared by native static desktop emitters.
pub fn static_package_isa() -> Result<cranelift_codegen::isa::OwnedTargetIsa, MnError> {
    configured_isa(
        TargetDesc::for_target(crate::mn_target::MnOsTarget::WinMsvc),
        "speed",
        None,
        true,
    )
}

fn configured_isa(
    target: TargetDesc,
    opt_level: &str,
    algorithm: Option<&str>,
    probe: bool,
) -> Result<cranelift_codegen::isa::OwnedTargetIsa, MnError> {
    let builder = target.isa_builder()?;
    let mut b = cranelift_codegen::settings::builder();
    b.set("opt_level", opt_level)
        .map_err(|e| MnError::Backend(format!("opt_level={opt_level}: {e}")))?;
    b.set("is_pic", "false")
        .map_err(|e| MnError::Backend(format!("flags: {e}")))?;
    if probe {
        // Large generated AGE functions can jump past the 4 KiB guard page
        // of a newly created Windows thread. Probe in the prologue instead
        // of forcing every host to precommit a large stack.
        for (key, value) in [
            ("enable_probestack", "true"),
            ("probestack_strategy", "inline"),
            ("probestack_size_log2", "12"),
        ] {
            b.set(key, value)
                .map_err(|e| MnError::Backend(format!("{key}: {e}")))?;
        }
    }
    if let Some(algorithm) = algorithm {
        b.set("regalloc_algorithm", algorithm)
            .map_err(|e| MnError::Backend(format!("regalloc_algorithm={algorithm}: {e}")))?;
    }
    let flags = cranelift_codegen::settings::Flags::new(b);
    builder
        .finish(flags)
        .map_err(|e| MnError::Backend(format!("isa finish: {e}")))
}

/// Cranelift signature of a MIR `MirType::Fn` under the private ABI
/// (PLAN-870 freeze §3): i32/bool/char cross as I32 (bool keeps logical
/// 0/1); Str/StrView cross as an (I64 ptr, I32 len) pair; Record and
/// RecordView cross as one I64 address; a Record RESULT crosses through a
/// trailing hidden `*mut` out parameter. Win x64 call conv.
pub fn cranelift_sig_of(module: &MirModule, ty: u32) -> Result<Signature, MnError> {
    cranelift_sig_of_for(module, ty, WINCALL)
}

/// PLAN-1165: the stateful lane's machine frame — the private ABI with a
/// leading `state: i64` parameter (the caller-owned instance state root).
/// A status word leads the returns (`0` = success, negative = a named
/// failure); a text leaf's `(ptr, len)` result is the one exception (three
/// register returns do not fit, and its failure rides the length channel).
pub fn cranelift_sig_of_stateful(
    module: &MirModule,
    ty: u32,
    conv: CallConv,
) -> Result<Signature, MnError> {
    let mut sig = cranelift_sig_of_language(module, ty, conv)?;
    sig.params
        .insert(0, AbiParam::new(cranelift_codegen::ir::types::I64));
    if stateful_carries_status(module, ty) {
        // PLAN-1165 B-3: the status word leads the returns (`0` = success,
        // negative = a named failure). The MIR signature is unchanged.
        sig.returns
            .insert(0, AbiParam::new(cranelift_codegen::ir::types::I32));
    }
    Ok(sig)
}

/// PLAN-1165 B-3: does this frame carry the status word? Everything except
/// a text leaf's `(ptr, len)` result, whose failure rides the negative
/// length channel the thunk already folds into `i32::MIN + code` (three
/// register returns do not fit the Windows x64 convention).
pub fn stateful_carries_status(module: &MirModule, ty: u32) -> bool {
    let Some(signature) = module.sig_of(ty) else {
        return true;
    };
    !matches!(
        module.types.get(signature.result as usize),
        Some(MirType::Str | MirType::StrView)
    )
}

/// PLAN-1040: the same private-ABI carrier mapping under a target-chosen
/// call convention (`WindowsFastcall` for the frozen Windows target,
/// `SystemV` for the Linux ELF target). Value surface is identical.
pub fn cranelift_sig_of_for(
    module: &MirModule,
    ty: u32,
    conv: CallConv,
) -> Result<Signature, MnError> {
    private_signature(module, ty, conv, false)
}

/// PLAN-1163 (T-03): the language lane's private signature — identical to
/// [`cranelift_sig_of_for`] except that a `Unit` RESULT is admitted as the
/// no-return shape (the language lowering's script-body/print call slots).
pub fn cranelift_sig_of_language(
    module: &MirModule,
    ty: u32,
    conv: CallConv,
) -> Result<Signature, MnError> {
    private_signature(module, ty, conv, true)
}

fn private_signature(
    module: &MirModule,
    ty: u32,
    conv: CallConv,
    unit_result: bool,
) -> Result<Signature, MnError> {
    let Some(sig) = module.sig_of(ty) else {
        return Err(MnError::Unsupported(
            "fn-sig",
            "type is not a function signature".to_string(),
        ));
    };
    let mut params = Vec::with_capacity(sig.params.len() + 1);
    for p in &sig.params {
        match module.types.get(*p as usize) {
            Some(MirType::I32) | Some(MirType::Bool) | Some(MirType::Char) => {
                params.push(AbiParam::new(cranelift_codegen::ir::types::I32))
            }
            Some(MirType::Str) | Some(MirType::StrView) => {
                params.push(AbiParam::new(cranelift_codegen::ir::types::I64));
                params.push(AbiParam::new(cranelift_codegen::ir::types::I32));
            }
            Some(MirType::Record(_)) | Some(MirType::RecordView(_)) => {
                params.push(AbiParam::new(cranelift_codegen::ir::types::I64));
            }
            None => {
                return Err(MnError::Unsupported(
                    "param",
                    "unknown parameter type is outside the private ABI".to_string(),
                ))
            }
            // PLAN-961: numeric params cross on their machine carriers
            // (i8/u8/u32/f32 → I32, i64/u64/f64 → I64; bit-exact).
            Some(MirType::I8) | Some(MirType::U8) | Some(MirType::U32) | Some(MirType::F32) => {
                params.push(AbiParam::new(cranelift_codegen::ir::types::I32))
            }
            Some(MirType::I64) | Some(MirType::U64) | Some(MirType::F64) => {
                params.push(AbiParam::new(cranelift_codegen::ir::types::I64))
            }
            // PLAN-946 / PLAN-1190: container and dynamic handles
            // (List/Variant/Dyn/Object) cross on the I64 handle carrier
            // exactly like records — View-mode source params keep the caller's
            // ownership (no cross-unit free).
            Some(MirType::List(_))
            | Some(MirType::Variant(_))
            | Some(MirType::Dyn)
            | Some(MirType::Object { .. })
            | Some(MirType::ExternHandle(_))
            | Some(MirType::Closure(_)) => {
                params.push(AbiParam::new(cranelift_codegen::ir::types::I64))
            }
            // Function-typed and out-of-scope (closures / dynamic)
            // parameter shapes stay a controlled rejection.
            Some(_) => {
                return Err(MnError::Unsupported(
                    "param",
                    "parameter type is outside the mn data/owned ABI".to_string(),
                ))
            }
        }
    }
    let ret = match module.types.get(sig.result as usize) {
        Some(MirType::I32) | Some(MirType::Bool) | Some(MirType::Char) => {
            vec![AbiParam::new(cranelift_codegen::ir::types::I32)]
        }
        Some(MirType::Str) | Some(MirType::StrView) => vec![
            AbiParam::new(cranelift_codegen::ir::types::I64),
            AbiParam::new(cranelift_codegen::ir::types::I32),
        ],
        Some(MirType::Record(_)) | Some(MirType::RecordView(_)) => {
            // Hidden out-aggregate parameter (782 ABI-E shape): the caller
            // passes the destination aggregate's address; no return value.
            params.push(AbiParam::new(cranelift_codegen::ir::types::I64));
            vec![]
        }
        None => {
            return Err(MnError::Unsupported(
                "result",
                "unknown result type is outside the private ABI".to_string(),
            ))
        }
        // PLAN-961: numeric results cross on their machine carriers.
        Some(MirType::I8) | Some(MirType::U8) | Some(MirType::U32) | Some(MirType::F32) => {
            vec![AbiParam::new(cranelift_codegen::ir::types::I32)]
        }
        Some(MirType::I64) | Some(MirType::U64) | Some(MirType::F64) => {
            vec![AbiParam::new(cranelift_codegen::ir::types::I64)]
        }
        // PLAN-946 / PLAN-1190: container and dynamic handles
        // (List/Variant/Dyn/Object) return on the I64 handle carrier.
        Some(MirType::List(_))
        | Some(MirType::Variant(_))
        | Some(MirType::Dyn)
        | Some(MirType::Object { .. })
        | Some(MirType::ExternHandle(_))
        | Some(MirType::Closure(_)) => {
            vec![AbiParam::new(cranelift_codegen::ir::types::I64)]
        }
        // PLAN-1163 (T-03): the language lane's Unit result — no value.
        Some(MirType::Unit) if unit_result => vec![],
        Some(_) => {
            return Err(MnError::Unsupported(
                "result",
                "result type is outside the mn data/owned ABI".to_string(),
            ))
        }
    };
    Ok(Signature {
        call_conv: conv,
        params,
        returns: ret,
    })
}

fn exit_sig() -> Signature {
    exit_sig_for(WINCALL)
}

fn exit_sig_for(conv: CallConv) -> Signature {
    Signature {
        call_conv: conv,
        params: vec![AbiParam::new(cranelift_codegen::ir::types::I32)],
        returns: vec![],
    }
}

/// Admission re-checks at the codegen door (contract §7.3): the input must
/// be a single-function unit of an ADMITTED profile with an admitted
/// import surface. PLAN-870 widens the admitted set to the three shared
/// MIR profiles (scalar + av.data/1 + av.owned/1); everything else stays a
/// controlled rejection. Rejected here with codegen count 0 — never NOP'd
/// past.
pub fn admit_unit(unit: &MirModule) -> Result<(), MnError> {
    admit_unit_in_mode(unit, lower::LowerMode::Legacy)
}

fn admit_unit_in_mode(unit: &MirModule, mode: lower::LowerMode) -> Result<(), MnError> {
    admit_unit_shape(unit, mode)?;
    if has_foreign(unit) {
        return Err(MnError::Unsupported(
            "foreign.authority",
            "use the current-host foreign codegen entry".into(),
        ));
    }
    Ok(())
}

fn has_foreign(unit: &MirModule) -> bool {
    unit.funcs.iter().any(|f| {
        f.blocks.iter().any(|b| {
            b.instrs
                .iter()
                .any(|i| matches!(i, ace_av_core::mir::MirInstr::ForeignCall { .. }))
        })
    })
}

/// PLAN-1163 (T-03): the language lane's host-call admission. The lane
/// keeps the console/1 host surface (the ordinary Auto source's `print`
/// spellings) and the frozen platform op table; a HostCall whose declared
/// symbol is not a console/1 symbol, or a PlatformCall outside the table
/// (or of the net category), is a named rejection — never a silent drop.
fn admit_language_host_calls(unit: &MirModule) -> Result<(), MnError> {
    for f in &unit.funcs {
        for b in &f.blocks {
            for i in &b.instrs {
                match i {
                    ace_av_core::mir::MirInstr::HostCall { host, .. } => {
                        let Some(h) = unit.host_imports.get(*host as usize) else {
                            return Err(MnError::Unsupported(
                                "host-console",
                                format!("host declaration {host} is missing in the unit"),
                            ));
                        };
                        if ace_av_core::host::signature(&h.symbol).is_none() {
                            return Err(MnError::Unsupported(
                                "host-console",
                                format!("host symbol `{}` is not a console/1 symbol", h.symbol),
                            ));
                        }
                    }
                    ace_av_core::mir::MirInstr::PlatformCall { host, args, .. } => {
                        let Some(h) = unit.host_imports.get(*host as usize) else {
                            return Err(MnError::Unsupported(
                                "host-console",
                                format!("host declaration {host} is missing in the unit"),
                            ));
                        };
                        let Some(spec) = ace_av_core::platform_io::lookup_symbol(&h.symbol) else {
                            return Err(MnError::Unsupported(
                                "host-console",
                                format!(
                                    "host symbol `{}` is not a supported platform.* symbol",
                                    h.symbol
                                ),
                            ));
                        };
                        if spec.category == ace_av_core::platform_io::CATEGORY_NET {
                            return Err(MnError::Unsupported(
                                "native.net-unsupported",
                                format!(
                                    "platform.net `{}` is outside the native support domain",
                                    h.symbol
                                ),
                            ));
                        }
                        if spec.params.len() != args.len() {
                            return Err(MnError::Unsupported(
                                "host-console",
                                format!("platform symbol `{}` arity mismatch", h.symbol),
                            ));
                        }
                        // The same structural capability/dimension checks the
                        // console lane applies to a platform declaration.
                        if let Err(err) = ace_av_core::platform_io::validate_import(unit, h, spec) {
                            return Err(MnError::Unsupported(
                                "host-console",
                                format!("{}: {}", err.code, err.message),
                            ));
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    Ok(())
}

/// PLAN-947: the console-lane admission door. Admits ONLY the host-console
/// profile, single-function shape, no foreign calls, and every live
/// `HostCall` must index a declared console/1 import whose symbol the
/// shared `av-core` host contract knows. The ordinary lanes
/// (`admit_unit`) keep rejecting the host-console profile unchanged —
/// PLAN-863's fail-closed compat contract is not relaxed.
pub fn admit_console_unit(unit: &MirModule) -> Result<(), MnError> {
    if !unit.is_host_console_profile() {
        return Err(MnError::Unsupported(
            "profile",
            format!(
                "the console lane admits only the host-console profile, not `{}`",
                unit.profile
            ),
        ));
    }
    if !unit.is_unit || unit.funcs.len() != 1 {
        return Err(MnError::Unsupported(
            "unit-shape",
            "console codegen consumes single-function units only".to_string(),
        ));
    }
    if has_foreign(unit) {
        return Err(MnError::Unsupported(
            "foreign.authority",
            "console units cannot carry foreign calls".into(),
        ));
    }
    let f = &unit.funcs[0];
    for b in &f.blocks {
        for i in &b.instrs {
            match i {
                ace_av_core::mir::MirInstr::HostCall { host, .. } => {
                    let Some(h) = unit.host_imports.get(*host as usize) else {
                        return Err(MnError::Unsupported(
                            "host-console",
                            format!("host declaration {host} is missing in the unit"),
                        ));
                    };
                    if ace_av_core::host::signature(&h.symbol).is_none() {
                        return Err(MnError::Unsupported(
                            "host-console",
                            format!("host symbol `{}` is not a console/1 symbol", h.symbol),
                        ));
                    }
                }
                ace_av_core::mir::MirInstr::PlatformCall { host, args, .. } => {
                    let Some(h) = unit.host_imports.get(*host as usize) else {
                        return Err(MnError::Unsupported(
                            "host-console",
                            format!("host declaration {host} is missing in the unit"),
                        ));
                    };
                    let Some(spec) = ace_av_core::platform_io::lookup_symbol(&h.symbol) else {
                        return Err(MnError::Unsupported(
                            "host-console",
                            format!(
                                "host symbol `{}` is not a supported platform.* symbol",
                                h.symbol
                            ),
                        ));
                    };
                    // PLAN-974: platform.net/1 — named rejection (outside
                    // the native lane's original support domain).
                    if spec.category == ace_av_core::platform_io::CATEGORY_NET {
                        return Err(MnError::Unsupported(
                            "native.net-unsupported",
                            format!(
                                "platform.net `{}` is outside the native support domain",
                                h.symbol
                            ),
                        ));
                    }
                    if let Err(err) = ace_av_core::platform_io::validate_import(unit, h, spec) {
                        return Err(MnError::Unsupported(
                            "host-console",
                            format!("{}: {}", err.code, err.message),
                        ));
                    }
                    if args.len() != spec.params.len() {
                        return Err(MnError::Unsupported(
                            "host-console",
                            format!("platform symbol `{}` arity mismatch", h.symbol),
                        ));
                    }
                    if !unit.capabilities.iter().any(|c| c == spec.capability) {
                        return Err(MnError::Unsupported(
                            "host-console",
                            format!(
                                "missing capability `{}` for `{}`",
                                spec.capability, h.symbol
                            ),
                        ));
                    }
                }
                _ => {}
            }
        }
    }
    for imp in &unit.imports {
        symbols::import_symbol(&unit.owner, &imp.symbol)?;
    }
    Ok(())
}

/// PLAN-1067: the scheduler-lane admission door. The scheduler profile is
/// the closures-superset MIR family, so the unit shape and the value
/// surface are the closures lane's; the additions are the scheduler
/// intrinsics (lowered to SCHED_* operations, so their declared import
/// entries are inert) and console/1 host imports (scheduler modules print
/// from main and from task drivers). Selected Win32 file and memory calls
/// share one serialized platform ledger.
pub fn admit_sched_unit(unit: &MirModule) -> Result<(), MnError> {
    if unit.profile != ace_av_core::contract::AV_CLOSURES_PROFILE {
        return Err(MnError::Unsupported(
            "profile",
            format!(
                "the scheduler lane admits the closures-superset profile, not `{}`",
                unit.profile
            ),
        ));
    }
    if !unit.is_unit || unit.funcs.len() != 1 {
        return Err(MnError::Unsupported(
            "unit-shape",
            "scheduler codegen consumes single-function units only".to_string(),
        ));
    }
    if has_foreign(unit) {
        return Err(MnError::Unsupported(
            "foreign.authority",
            "scheduler units cannot carry foreign calls".into(),
        ));
    }
    for b in &unit.funcs[0].blocks {
        for i in &b.instrs {
            match i {
                ace_av_core::mir::MirInstr::HostCall { host, .. } => {
                    let Some(h) = unit.host_imports.get(*host as usize) else {
                        return Err(MnError::Unsupported(
                            "host-console",
                            format!("host declaration {host} is missing in the unit"),
                        ));
                    };
                    if ace_av_core::host::signature(&h.symbol).is_none() {
                        return Err(MnError::Unsupported(
                            "host-console",
                            format!("host symbol `{}` is not a console/1 symbol", h.symbol),
                        ));
                    }
                }
                ace_av_core::mir::MirInstr::PlatformCall { host, args, .. } => {
                    use ace_av_core::platform_io;
                    let decl = unit.host_imports.get(*host as usize).ok_or_else(|| {
                        MnError::Unsupported(
                            "native.sched-platform",
                            "missing platform declaration".into(),
                        )
                    })?;
                    let spec = platform_io::lookup_symbol(&decl.symbol).ok_or_else(|| {
                        MnError::Unsupported(
                            "native.sched-platform",
                            format!("unknown platform symbol {}", decl.symbol),
                        )
                    })?;
                    if !crate::platform_io::scheduler_supports(spec.kind)
                        || args.len() != spec.params.len()
                        || !unit.capabilities.iter().any(|cap| cap == spec.capability)
                    {
                        return Err(MnError::Unsupported(
                            "native.sched-platform",
                            format!("{} lacks a scheduler-safe platform provider", decl.symbol),
                        ));
                    }
                    platform_io::validate_import(unit, decl, spec).map_err(|error| {
                        MnError::Unsupported(
                            "native.sched-platform",
                            format!("{}: {}", error.code, error.message),
                        )
                    })?;
                }
                _ => {}
            }
        }
    }
    for imp in &unit.imports {
        if imp.symbol.starts_with("__sched_") {
            // Lowered into SCHED_* operations: the declared entry is inert.
            continue;
        }
        symbols::import_symbol(&unit.owner, &imp.symbol)?;
    }
    Ok(())
}

fn admit_unit_shape(unit: &MirModule, mode: lower::LowerMode) -> Result<(), MnError> {
    // PLAN-961: the closures profile (the numeric source surface's MIR
    // family) joins the admitted set — its numeric emission rides the
    // same object lane.
    let admitted = unit.profile == AV_PROFILE
        || unit.profile == AV_DATA_PROFILE
        || unit.profile == AV_OWNED_PROFILE
        || unit.profile == ace_av_core::contract::AV_CLOSURES_PROFILE
        || unit.profile == ace_av_core::contract::AV_COLLECTIONS_PROFILE;
    if !admitted {
        return Err(MnError::Unsupported(
            "profile",
            format!(
                "profile `{}` is not one of `{AV_PROFILE}`/`{AV_DATA_PROFILE}`/`{AV_OWNED_PROFILE}`",
                unit.profile
            ),
        ));
    }
    if !unit.is_unit || unit.funcs.len() != 1 {
        return Err(MnError::Unsupported(
            "unit-shape",
            "codegen consumes single-function units only".to_string(),
        ));
    }
    // Defensive wide-scalar touch check (freeze §4): R2-N stays closed —
    // any REACHED wide numeric type (slot, signature, or record field)
    // rejects by name even though the type table itself may carry dead
    // entries.
    let mut seen = std::collections::BTreeSet::new();
    let f = &unit.funcs[0];
    let mut touched: Vec<u32> = vec![f.sig];
    for s in &f.slots {
        touched.push(s.ty);
    }
    for imp in &unit.imports {
        touched.push(imp.sig);
    }
    for i in &f.blocks {
        for ins in &i.instrs {
            if let ace_av_core::mir::MirInstr::Aggregate { record_ty, .. } = ins {
                touched.push(*record_ty);
            }
        }
    }
    while let Some(t) = touched.pop() {
        if !seen.insert(t) {
            continue;
        }
        match unit.types.get(t as usize) {
            // PLAN-961: the R2-N wide-type gate is superseded — wide
            // and narrow numeric types are the delivered numeric surface
            // (spec delta SD-01); their carriers are machine-only.
            Some(MirType::Record(r)) | Some(MirType::RecordView(r)) => {
                for fd in &r.fields {
                    touched.push(fd.ty);
                }
            }
            Some(MirType::Fn(s)) => {
                for p in &s.params {
                    touched.push(*p);
                }
                touched.push(s.result);
            }
            _ => {}
        }
    }
    for imp in &unit.imports {
        if stateful_age_import(mode, &imp.symbol) {
            continue;
        }
        symbols::import_symbol(&unit.owner, &imp.symbol)?;
    }
    // Touched wide CONSTANTS (freeze §4/§7): R2-N stays closed — a Const
    // instruction referencing a wide numeric constant rejects by name
    // (unreferenced dead table entries do not).
    for i in &f.blocks {
        for ins in &i.instrs {
            if let ace_av_core::mir::MirInstr::Const { value, .. } = ins {
                match unit.consts.get(*value as usize) {
                    // PLAN-961: numeric constants (wide and narrow) are
                    // the delivered surface — bit-exact carriers (SD-01).
                    _ => {}
                }
            }
        }
    }
    Ok(())
}

fn stateful_age_import(mode: lower::LowerMode, symbol: &str) -> bool {
    mode == lower::LowerMode::Stateful
        && crate::acmod_host::host_present()
        && crate::acmod_host::age_service_id(symbol).is_some()
}

/// One emitted unit object: the COFF or ELF bytes plus the declared identities
/// the A10' manifest records (export symbol + resolved import symbols).
#[derive(Debug)]
pub struct UnitObject {
    pub symbol: String,
    pub bytes: Vec<u8>,
    /// (MIR import symbol, resolved link symbol) in table order.
    pub imports: Vec<(String, String)>,
}

/// Lower and emit one verified MIR unit to a relocatable COFF object.
pub fn emit_unit_coff(unit: &MirModule) -> Result<UnitObject, MnError> {
    emit_unit_coff_impl(
        unit,
        None,
        None,
        lower::LowerMode::Numeric,
        false,
        TargetDesc::WINDOWS_X86_64,
        None,
    )
    .map(|(object, _)| object)
}

pub fn emit_program_unit_coff(unit: &MirModule) -> Result<UnitObject, MnError> {
    emit_unit_coff_impl(
        unit,
        None,
        None,
        lower::LowerMode::Program,
        false,
        TargetDesc::WINDOWS_X86_64,
        None,
    )
    .map(|(object, _)| object)
}

/// PLAN-1501: target-explicit ELF counterpart of `emit_program_unit_coff`.
pub(crate) fn emit_program_unit_elf_for(
    target: TargetDesc,
    unit: &MirModule,
) -> Result<UnitObject, MnError> {
    emit_unit_coff_impl(
        unit,
        None,
        None,
        lower::LowerMode::Program,
        false,
        target,
        None,
    )
    .map(|(object, _)| object)
}

/// PLAN-1165: emit one unit on the stateful lane (cells addressed through
/// the leading `state` parameter; no module data object for cells).
pub fn emit_program_unit_stateful(unit: &MirModule) -> Result<UnitObject, MnError> {
    emit_program_unit_stateful_with(unit, false)
}

/// PLAN-1190 (D-1174-01): `emit_program_unit_stateful` for a unit with
/// error edges — its `Invoke`-guarded blocks then catch their own failures
/// (the unwind edge) and `Raise` delivers in-frame. A unit without error
/// edges emits exactly as before.
pub fn emit_program_unit_stateful_with(
    unit: &MirModule,
    lang_err: bool,
) -> Result<UnitObject, MnError> {
    emit_stateful_unit_with_console(unit, lang_err, false)
}

pub(crate) fn emit_stateful_unit_with_console(
    unit: &MirModule,
    lang_err: bool,
    console: bool,
) -> Result<UnitObject, MnError> {
    emit_unit_coff_mode(
        unit,
        None,
        None,
        lower::LowerMode::Stateful,
        console,
        TargetDesc::WINDOWS_X86_64,
        None,
        lang_err,
    )
    .map(|(object, _)| object)
}

pub(crate) fn scalar_global_carrier(ty: Option<&MirType>) -> Option<ir::Type> {
    match ty {
        Some(
            MirType::I32
            | MirType::Bool
            | MirType::Char
            | MirType::I8
            | MirType::U8
            | MirType::U32
            | MirType::F32,
        ) => Some(ir::types::I32),
        Some(MirType::I64 | MirType::U64 | MirType::F64) => Some(ir::types::I64),
        _ => None,
    }
}

/// PLAN-1165: the stateful lane's admission. It supersedes
/// `admit_program_startup` for this lane: cells are state-root slots
/// (scalars, owned `str` pairs and records), initializers keep the MIR
/// zero-argument `I32` rule, and `GlobalTake` is admitted for owned cells.
/// The stateful closure may not take a function address — a callback would
/// lose the state word — so `func_addr`/`call_indirect` are refused here.
pub fn admit_stateful_module(module: &MirModule) -> Result<(), MnError> {
    for global in &module.globals {
        let cell = module.types.get(global.ty as usize);
        // B-2: scalars ride a machine word, `str` rides an owned (ptr,len)
        // pair, records arrive with B-4.
        let carrier = scalar_global_carrier(cell).is_some()
            || matches!(
                cell,
                Some(MirType::Str | MirType::StrView | MirType::Record(_))
            )
            // PLAN-1167 L1: a list cell holds the collections runtime handle
            // (the element shape is admitted by the root layout).
            // PLAN-1174: an optional record (`Option<T>` variant) shares the
            // same 16-byte collections Cell carrier.
            || matches!(cell, Some(MirType::List(_) | MirType::Variant(_)));
        if !carrier {
            return Err(MnError::Unsupported(
                "acmod.state.unsupported-carrier",
                format!(
                    "cell `{}` has no state-root carrier: the lane carries scalars, `str`, records and list handles",
                    global.name
                ),
            ));
        }
    }
    for &initializer in &module.init {
        let signature = module
            .funcs
            .get(initializer as usize)
            .and_then(|f| module.sig_of(f.sig));
        if !signature.is_some_and(|sig| {
            sig.params.is_empty()
                && matches!(module.types.get(sig.result as usize), Some(MirType::I32))
        }) {
            return Err(MnError::Unsupported(
                "acmod.state.initializer",
                "a state-root initializer is a zero-argument MIR function returning I32".into(),
            ));
        }
    }
    // `GlobalTake` moves an owned cell (`str` or record); a scalar take has
    // no ownership to move.
    for func in &module.funcs {
        for block in &func.blocks {
            for ins in &block.instrs {
                if let ace_av_core::mir::MirInstr::GlobalTake { global, .. } = ins {
                    let cell = module
                        .globals
                        .get(*global as usize)
                        .and_then(|g| module.types.get(g.ty as usize));
                    if !matches!(
                        cell,
                        Some(MirType::Str | MirType::StrView | MirType::Record(_))
                    ) {
                        return Err(MnError::Unsupported(
                            "acmod.state.take",
                            "GlobalTake is defined for an owned cell (`str` or record)".into(),
                        ));
                    }
                }
            }
        }
    }
    if module
        .funcs
        .iter()
        .flat_map(|func| &func.blocks)
        .flat_map(|block| &block.instrs)
        .any(|ins| {
            // The closure surface is what takes a machine code pointer
            // (`closures_lower` binds `func_addr` in `CreateClosure` and
            // calls indirectly in `CallClosure`).
            matches!(
                ins,
                ace_av_core::mir::MirInstr::CreateClosure { .. }
                    | ace_av_core::mir::MirInstr::CallClosure { .. }
            )
        })
    {
        return Err(MnError::Unsupported(
            "acmod.state.function-address",
            "the stateful closure cannot take a function address: a callback would lose the state word"
                .into(),
        ));
    }
    Ok(())
}

pub fn admit_program_startup(module: &MirModule) -> Result<(), MnError> {
    for global in &module.globals {
        if scalar_global_carrier(module.types.get(global.ty as usize)).is_none() {
            return Err(MnError::Unsupported(
                "global-carrier",
                format!("{} lacks a scalar global carrier", global.name),
            ));
        }
    }
    for &initializer in &module.init {
        let signature = module
            .funcs
            .get(initializer as usize)
            .and_then(|f| module.sig_of(f.sig));
        if !signature.is_some_and(|sig| {
            sig.params.is_empty()
                && matches!(module.types.get(sig.result as usize), Some(MirType::I32))
        }) {
            return Err(MnError::Unsupported(
                "global-initializer",
                "native initializer requires a zero-argument I32 return".into(),
            ));
        }
    }
    if module
        .funcs
        .iter()
        .flat_map(|func| &func.blocks)
        .flat_map(|block| &block.instrs)
        .any(|ins| matches!(ins, ace_av_core::mir::MirInstr::GlobalTake { .. }))
    {
        return Err(MnError::Unsupported(
            "global-take",
            "the scalar global lane cannot move owned global values".into(),
        ));
    }
    Ok(())
}

pub fn emit_program_wrapper_coff(module: &MirModule) -> Result<Vec<u8>, MnError> {
    admit_program_startup(module)?;
    let entry = module
        .funcs
        .get(module.entry as usize)
        .ok_or_else(|| MnError::Unsupported("entry", "missing program entry".into()))?;
    let symbol = symbols::function_symbol(&module.owner, &entry.name);
    emit_wrapper_coff_impl(&symbol, None, Some(module)).map(|(bytes, _)| bytes)
}

/// PLAN-1097 T-02: the scalar global cells of a program as a STANDALONE
/// data object — the same definitions the program wrapper carries, without
/// `ac_start`, without the entry call and without `ExitProcess`. It is what
/// a loadable module links its unit objects against (each unit imports
/// `acg.<owner-axis>.<ordinal>`), and it is why the cells stay addressable
/// from the host: the symbols are `Linkage::Export`, so a PE export table
/// can hand their addresses across the module boundary.
pub fn emit_program_data_coff(module: &MirModule) -> Result<Vec<u8>, MnError> {
    admit_program_startup(module)?;
    let isa = make_isa()?;
    let builder = ObjectBuilder::new(isa, "mn8-mod-data", default_libcall_names())
        .map_err(|e| MnError::Backend(format!("object builder: {e}")))?;
    let mut om = ObjectModule::new(builder);
    for (index, global) in module.globals.iter().enumerate() {
        let symbol = symbols::global_symbol(&module.owner, index as u32);
        let id = om
            .declare_data(&symbol, Linkage::Export, true, false)
            .map_err(|error| MnError::Backend(format!("declare {symbol}: {error}")))?;
        let size = scalar_global_carrier(module.types.get(global.ty as usize))
            .ok_or_else(|| {
                MnError::Unsupported(
                    "global-carrier",
                    format!("{} lacks a scalar global carrier", global.name),
                )
            })?
            .bytes() as usize;
        let mut storage = cranelift_module::DataDescription::new();
        storage.define_zeroinit(size);
        storage.set_align(size as u64);
        om.define_data(id, &storage)
            .map_err(|error| MnError::Backend(format!("define {symbol}: {error}")))?;
    }
    om.finish()
        .emit()
        .map_err(|e| MnError::Backend(format!("emit module data: {e}")))
}

/// PLAN-947: lower and emit one host-console unit. Console admission is a
/// dedicated door — the ordinary single-function lanes keep rejecting the
/// host-console profile (the PLAN-863 compat contract is unchanged); this
/// entry admits ONLY the host-console profile and emits console/1 host
/// calls against the console shim import.
pub fn emit_console_unit_coff(unit: &MirModule) -> Result<UnitObject, MnError> {
    emit_unit_coff_impl(
        unit,
        None,
        None,
        lower::LowerMode::Console,
        true,
        TargetDesc::WINDOWS_X86_64,
        None,
    )
    .map(|(object, _)| object)
}

/// PLAN-1067: lower and emit one scheduler-lane unit (the closures-superset
/// value surface + SCHED_* operations + console/1 host calls). The lane
/// table resolves each SCHED_SPAWN/SCHED_GO callee index to its unit symbol
/// and parameter kinds.
pub fn emit_sched_unit_coff(
    unit: &MirModule,
    sched: &lower::SchedCtx,
) -> Result<UnitObject, MnError> {
    emit_unit_coff_impl(
        unit,
        None,
        None,
        lower::LowerMode::Sched,
        false,
        TargetDesc::WINDOWS_X86_64,
        Some(sched),
    )
    .map(|(object, _)| object)
}

/// PLAN-1040: lower and emit one host-console unit for the Linux x86-64
/// ELF target (System V carriers, `mn_exit` trap import). Same admission
/// door, same value surface — only the target object format differs.
pub fn emit_console_unit_elf(unit: &MirModule) -> Result<UnitObject, MnError> {
    emit_console_unit_elf_for_target(TargetDesc::LINUX_X86_64, unit)
}

pub(crate) fn prepare_elf_data(target: TargetDesc, ctx: &mut cranelift_codegen::Context) {
    if target == TargetDesc::LINUX_AARCH64 {
        // cranelift-object 0.126 cannot encode ADR_PREL_PG_HI21 for
        // colocated data. Use the non-PIC far form (ABS64 literal pool)
        // for this target only, including console literals and scratch.
        // Taking a local code address (task trampoline or closure) has
        // the same ADRP restriction as data.
        for function in ctx.func.dfg.ext_funcs.values_mut() {
            function.colocated = false;
        }
        for value in ctx.func.global_values.values_mut() {
            if let ir::GlobalValueData::Symbol { colocated, .. } = value {
                *colocated = false;
            }
        }
    }
}

/// Emit a checked console unit for a specific Linux object target. This
/// does not grant permission to link, load a runtime, or execute the unit.
pub fn emit_console_unit_elf_for_target(
    target: TargetDesc,
    unit: &MirModule,
) -> Result<UnitObject, MnError> {
    if target.object_format() != ObjectFormat::Elf {
        return Err(MnError::Unsupported(
            "target",
            format!("{} is not an ELF object target", target.triple()),
        ));
    }
    emit_unit_coff_impl(
        unit,
        None,
        None,
        lower::LowerMode::Console,
        true,
        target,
        None,
    )
    .map(|(object, _)| object)
}

/// PLAN-1163 (T-03): the ordinary-language lane's unit object — the
/// `Language` emission mode (numeric value surface + console/1 host calls
/// + the Unit token value), the private ABI with the Unit no-return shape,
/// and the console/1 host-call door. Link accepts the console shim object
/// the host calls dispatch to.
pub fn emit_language_unit_coff(unit: &MirModule) -> Result<UnitObject, MnError> {
    emit_language_unit_coff_with(unit, false)
}

/// PLAN-1170 T-03 (D-1170-04): `emit_language_unit_coff` for a program that
/// carries language-error edges — the unit then checks the link's
/// language-error record at every return and implements `Invoke` / `Raise` /
/// `LangFail`. `lang_err == false` is the frozen language emission.
pub fn emit_language_unit_coff_with(
    unit: &MirModule,
    lang_err: bool,
) -> Result<UnitObject, MnError> {
    emit_language_unit_coff_with_foreign(unit, lang_err, None)
}

/// PLAN-1164 (T-04): `emit_language_unit_coff_with` carrying an explicitly
/// admitted prepared foreign provider contract (`use.rs` / `use.c`).
pub fn emit_language_unit_coff_with_foreign(
    unit: &MirModule,
    lang_err: bool,
    environment: Option<&ace_foreign_contract::manual::AdmittedForeign>,
) -> Result<UnitObject, MnError> {
    emit_unit_coff_mode(
        unit,
        environment,
        None,
        lower::LowerMode::Language,
        false,
        TargetDesc::WINDOWS_X86_64,
        None,
        lang_err,
    )
    .map(|(object, _)| object)
}

/// PLAN-1181: the Linux System V ELF counterpart of `emit_language_unit_coff_with`.
/// Same admission door and language lowering, targeting `MnOsTarget::LinuxGnu`.
pub fn emit_language_unit_elf_with(
    unit: &MirModule,
    lang_err: bool,
) -> Result<UnitObject, MnError> {
    emit_unit_coff_mode(
        unit,
        None,
        None,
        lower::LowerMode::Language,
        false,
        TargetDesc::LINUX_X86_64,
        None,
        lang_err,
    )
    .map(|(object, _)| object)
}

/// PLAN-1181: Linux System V startup wrapper (`ac_start`) for the generic
/// ordinary-language ELF lane: optional `ac_rt_trace_ops(0)` and
/// `mn_lang_error_report()` when `lang_error` is set, calling `entry_symbol`
/// (with `i32` or `unit` result) and exiting via `mn_exit`.
pub fn emit_language_wrapper_elf(
    entry_symbol: &str,
    unit_entry: bool,
    lang_error: bool,
) -> Result<Vec<u8>, MnError> {
    emit_language_wrapper_elf_with(entry_symbol, unit_entry, lang_error, false)
}

/// PLAN-1258: like `emit_language_wrapper_elf`, optionally reporting wide
/// 32-bit `i32` exits (`< 0 || > 255`) via `mn_lang_exit_report` before `mn_exit`.
pub fn emit_language_wrapper_elf_with(
    entry_symbol: &str,
    unit_entry: bool,
    lang_error: bool,
    report_wide_exit: bool,
) -> Result<Vec<u8>, MnError> {
    emit_language_wrapper_for(
        TargetDesc::LINUX_X86_64,
        entry_symbol,
        unit_entry,
        lang_error,
        report_wide_exit,
    )
}

pub(crate) fn emit_language_wrapper_for(
    target: TargetDesc,
    entry_symbol: &str,
    unit_entry: bool,
    lang_error: bool,
    report_wide_exit: bool,
) -> Result<Vec<u8>, MnError> {
    let isa = make_isa_for_target(target)?;
    let builder = ObjectBuilder::new(isa, "mn-lang-start-elf", default_libcall_names())
        .map_err(|e| MnError::Backend(format!("object builder: {e}")))?;
    let mut om = ObjectModule::new(builder);
    let sysv = CallConv::SystemV;
    let entry_sig = Signature {
        call_conv: sysv,
        params: vec![],
        returns: if unit_entry {
            vec![]
        } else {
            vec![AbiParam::new(ir::types::I32)]
        },
    };
    let entry_id = om
        .declare_function(entry_symbol, Linkage::Import, &entry_sig)
        .map_err(|e| MnError::Backend(format!("declare entry {entry_symbol}: {e}")))?;
    let exit_sig = Signature {
        call_conv: sysv,
        params: vec![AbiParam::new(ir::types::I32)],
        returns: vec![],
    };
    let exit_id = om
        .declare_function(crate::config::LINUX_EXIT_SYMBOL, Linkage::Import, &exit_sig)
        .map_err(|e| MnError::Backend(format!("declare mn_exit: {e}")))?;
    let wide_exit_id = if report_wide_exit && !unit_entry {
        Some(
            om.declare_function(
                crate::console::LANG_EXIT_REPORT_SYMBOL,
                Linkage::Import,
                &exit_sig,
            )
            .map_err(|e| MnError::Backend(format!("declare mn_lang_exit_report: {e}")))?,
        )
    } else {
        None
    };
    let start_sig = Signature {
        call_conv: sysv,
        params: vec![],
        returns: vec![],
    };
    let (ops_id, report_id) = if lang_error {
        let ops_sig = Signature {
            call_conv: sysv,
            params: vec![AbiParam::new(ir::types::I32)],
            returns: vec![],
        };
        let ops = om
            .declare_function(
                crate::console::LANG_TRACE_OPS_SYMBOL,
                Linkage::Import,
                &ops_sig,
            )
            .map_err(|e| MnError::Backend(format!("declare trace ops: {e}")))?;
        let rep = om
            .declare_function(
                crate::console::LANG_ERROR_REPORT_SYMBOL,
                Linkage::Import,
                &start_sig,
            )
            .map_err(|e| MnError::Backend(format!("declare lang error report: {e}")))?;
        (Some(ops), Some(rep))
    } else {
        (None, None)
    };
    let start_id = om
        .declare_function(crate::config::START_SYMBOL, Linkage::Export, &start_sig)
        .map_err(|e| MnError::Backend(format!("declare start: {e}")))?;
    let mut ctx = om.make_context();
    ctx.func.signature = start_sig;
    {
        let mut fbc = cranelift_frontend::FunctionBuilderContext::new();
        let mut fb = cranelift_frontend::FunctionBuilder::new(&mut ctx.func, &mut fbc);
        let blk = fb.create_block();
        fb.switch_to_block(blk);
        fb.seal_block(blk);
        if let Some(ops) = ops_id {
            let ops_ref = om.declare_func_in_func(ops, fb.func);
            let off = fb.ins().iconst(ir::types::I32, 0);
            fb.ins().call(ops_ref, &[off]);
        }
        // ARM64 text tracing defaults off. V04/V05 explicitly need the
        // per-operation log on generic, non-erroring language programs.
        #[cfg(all(test, target_os = "linux", target_arch = "aarch64"))]
        if !lang_error
            && target == TargetDesc::LINUX_AARCH64
            && crate::linux_lang::spark_1338::probe().is_some()
        {
            let ops = om
                .declare_function(
                    crate::console::LANG_TRACE_OPS_SYMBOL,
                    Linkage::Import,
                    &exit_sig,
                )
                .map_err(|e| MnError::Backend(format!("declare trace ops: {e}")))?;
            let ops_ref = om.declare_func_in_func(ops, fb.func);
            let on = fb.ins().iconst(ir::types::I32, 1);
            fb.ins().call(ops_ref, &[on]);
        }
        let entry_ref = om.declare_func_in_func(entry_id, fb.func);
        let exit_ref = om.declare_func_in_func(exit_id, fb.func);
        let result = if unit_entry {
            fb.ins().call(entry_ref, &[]);
            fb.ins().iconst(ir::types::I32, 0)
        } else {
            let call = fb.ins().call(entry_ref, &[]);
            fb.inst_results(call)[0]
        };
        if let Some(rep) = report_id {
            let rep_ref = om.declare_func_in_func(rep, fb.func);
            fb.ins().call(rep_ref, &[]);
        }
        if let Some(wide_id) = wide_exit_id {
            let wide_ref = om.declare_func_in_func(wide_id, fb.func);
            fb.ins().call(wide_ref, &[result]);
        }
        fb.ins().call(exit_ref, &[result]);
        fb.ins().return_(&[]);
        fb.finalize();
    }
    prepare_elf_data(target, &mut ctx);
    om.define_function(start_id, &mut ctx)
        .map_err(|e| MnError::Backend(format!("define start: {e}")))?;
    om.finish()
        .emit()
        .map_err(|e| MnError::Backend(format!("emit language elf wrapper: {e}")))
}

/// PLAN-1501: target-explicit ELF startup wrapper with scalar global cell
/// definitions and startup initializers (AArch64 counterpart of
/// `emit_program_wrapper_coff`).
pub(crate) fn emit_program_wrapper_elf_for(
    target: TargetDesc,
    module: &MirModule,
    unit_entry: bool,
    report_wide_exit: bool,
) -> Result<Vec<u8>, MnError> {
    admit_program_startup(module)?;
    let entry = module
        .funcs
        .get(module.entry as usize)
        .ok_or_else(|| MnError::Unsupported("entry", "missing program entry".into()))?;
    let entry_symbol = symbols::function_symbol(&module.owner, &entry.name);
    let isa = make_isa_for_target(target)?;
    let builder = ObjectBuilder::new(isa, "mn-prog-start-elf", default_libcall_names())
        .map_err(|e| MnError::Backend(format!("object builder: {e}")))?;
    let mut om = ObjectModule::new(builder);
    let sysv = CallConv::SystemV;
    let init_sig = Signature {
        call_conv: sysv,
        params: vec![],
        returns: vec![AbiParam::new(ir::types::I32)],
    };
    let entry_sig = Signature {
        call_conv: sysv,
        params: vec![],
        returns: if unit_entry {
            vec![]
        } else {
            vec![AbiParam::new(ir::types::I32)]
        },
    };
    let entry_id = om
        .declare_function(&entry_symbol, Linkage::Import, &entry_sig)
        .map_err(|e| MnError::Backend(format!("declare entry {entry_symbol}: {e}")))?;
    for (index, global) in module.globals.iter().enumerate() {
        let symbol = symbols::global_symbol(&module.owner, index as u32);
        let id = om
            .declare_data(&symbol, Linkage::Export, true, false)
            .map_err(|error| MnError::Backend(format!("declare {symbol}: {error}")))?;
        let size = scalar_global_carrier(module.types.get(global.ty as usize))
            .expect("checked scalar global")
            .bytes() as usize;
        let mut storage = cranelift_module::DataDescription::new();
        storage.define_zeroinit(size);
        storage.set_align(size as u64);
        om.define_data(id, &storage)
            .map_err(|error| MnError::Backend(format!("define {symbol}: {error}")))?;
    }
    let mut initializers = Vec::with_capacity(module.init.len());
    for &index in &module.init {
        let symbol = symbols::function_symbol(&module.owner, &module.funcs[index as usize].name);
        let id = om
            .declare_function(&symbol, Linkage::Import, &init_sig)
            .map_err(|error| MnError::Backend(format!("declare {symbol}: {error}")))?;
        initializers.push(id);
    }
    let exit_sig = Signature {
        call_conv: sysv,
        params: vec![AbiParam::new(ir::types::I32)],
        returns: vec![],
    };
    let exit_id = om
        .declare_function(crate::config::LINUX_EXIT_SYMBOL, Linkage::Import, &exit_sig)
        .map_err(|e| MnError::Backend(format!("declare mn_exit: {e}")))?;
    let wide_exit_id = if report_wide_exit && !unit_entry {
        Some(
            om.declare_function(
                crate::console::LANG_EXIT_REPORT_SYMBOL,
                Linkage::Import,
                &exit_sig,
            )
            .map_err(|e| MnError::Backend(format!("declare mn_lang_exit_report: {e}")))?,
        )
    } else {
        None
    };
    let start_sig = Signature {
        call_conv: sysv,
        params: vec![],
        returns: vec![],
    };
    let start_id = om
        .declare_function(crate::config::START_SYMBOL, Linkage::Export, &start_sig)
        .map_err(|e| MnError::Backend(format!("declare start: {e}")))?;
    let mut ctx = om.make_context();
    ctx.func.signature = start_sig;
    {
        let mut fbc = cranelift_frontend::FunctionBuilderContext::new();
        let mut fb = cranelift_frontend::FunctionBuilder::new(&mut ctx.func, &mut fbc);
        let blk = fb.create_block();
        fb.switch_to_block(blk);
        fb.seal_block(blk);
        for initializer in initializers {
            let callee = om.declare_func_in_func(initializer, fb.func);
            fb.ins().call(callee, &[]);
        }
        let entry_ref = om.declare_func_in_func(entry_id, fb.func);
        let exit_ref = om.declare_func_in_func(exit_id, fb.func);
        let result = if unit_entry {
            fb.ins().call(entry_ref, &[]);
            fb.ins().iconst(ir::types::I32, 0)
        } else {
            let call = fb.ins().call(entry_ref, &[]);
            fb.inst_results(call)[0]
        };
        if let Some(wide_id) = wide_exit_id {
            let wide_ref = om.declare_func_in_func(wide_id, fb.func);
            fb.ins().call(wide_ref, &[result]);
        }
        fb.ins().call(exit_ref, &[result]);
        fb.ins().return_(&[]);
        fb.finalize();
    }
    prepare_elf_data(target, &mut ctx);
    om.define_function(start_id, &mut ctx)
        .map_err(|e| MnError::Backend(format!("define start: {e}")))?;
    om.finish()
        .emit()
        .map_err(|e| MnError::Backend(format!("emit program elf wrapper: {e}")))
}

/// PLAN-1170 (T-02): one unit of an ordinary-language module that carries
/// scheduler operations — the `Language` emission mode (Unit token value,
/// language signatures, console/1 host-call door) plus the PLAN-1067 lane
/// table, so every SCHED_* operation lowers against the real
/// `mn.sched.runtime/1` helpers exactly like the scheduler lane.
pub fn emit_language_sched_unit_coff(
    unit: &MirModule,
    sched: &lower::SchedCtx,
) -> Result<UnitObject, MnError> {
    emit_language_sched_unit_coff_with(unit, sched, false)
}

/// PLAN-1170 T-03 (D-1170-04): `emit_language_sched_unit_coff` for a program
/// with language-error edges (the record is the scheduler runtime's
/// thread-local one; a task driver that fails reports it from its thunk).
pub fn emit_language_sched_unit_coff_with(
    unit: &MirModule,
    sched: &lower::SchedCtx,
    lang_err: bool,
) -> Result<UnitObject, MnError> {
    emit_unit_coff_mode(
        unit,
        None,
        None,
        lower::LowerMode::Language,
        false,
        TargetDesc::WINDOWS_X86_64,
        Some(sched),
        lang_err,
    )
    .map(|(object, _)| object)
}

/// PLAN-1267: System V ELF twin of `emit_language_sched_unit_coff_with`.
pub fn emit_language_sched_unit_elf_with(
    unit: &MirModule,
    sched: &lower::SchedCtx,
    lang_err: bool,
) -> Result<UnitObject, MnError> {
    emit_unit_coff_mode(
        unit,
        None,
        None,
        lower::LowerMode::Language,
        false,
        TargetDesc::LINUX_X86_64,
        Some(sched),
        lang_err,
    )
    .map(|(object, _)| object)
}

/// PLAN-1272: System V ELF unit emitter for ordinary-language modules with an
/// admitted foreign environment (`AdmittedForeign`).
pub fn emit_language_foreign_unit_elf_with(
    unit: &MirModule,
    environment: Option<&ace_foreign_contract::manual::AdmittedForeign>,
    lang_err: bool,
) -> Result<UnitObject, MnError> {
    emit_unit_coff_mode(
        unit,
        environment,
        None,
        lower::LowerMode::Language,
        false,
        TargetDesc::LINUX_X86_64,
        None,
        lang_err,
    )
    .map(|(object, _)| object)
}

/// PLAN-1473: AAPCS64 ELF unit emitter for ordinary-language modules with an
/// admitted foreign environment (`AdmittedForeign`).
pub fn emit_arm_language_foreign_unit_elf_with(
    unit: &MirModule,
    environment: Option<&ace_foreign_contract::manual::AdmittedForeign>,
    lang_err: bool,
) -> Result<UnitObject, MnError> {
    emit_arm_language_unit(unit, environment, None, lang_err, false)
}

pub(crate) fn emit_arm_language_unit(
    unit: &MirModule,
    environment: Option<&ace_foreign_contract::manual::AdmittedForeign>,
    sched: Option<&lower::SchedCtx>,
    lang_err: bool,
    trap: bool,
) -> Result<UnitObject, MnError> {
    emit_unit_coff_mode(
        unit,
        environment,
        None,
        if trap {
            lower::LowerMode::TrapProbe
        } else {
            lower::LowerMode::Language
        },
        false,
        TargetDesc::LINUX_AARCH64,
        sched,
        lang_err,
    )
    .map(|(obj, _)| obj)
}

/// Self-contained checked scalar units use the same reason-carrying
/// arithmetic lowering as the ordinary language TrapProbe.
pub(crate) fn emit_scalar_probe_elf(
    target: TargetDesc,
    unit: &MirModule,
) -> Result<UnitObject, MnError> {
    emit_unit_coff_impl(
        unit,
        None,
        None,
        lower::LowerMode::TrapProbe,
        unit.is_host_console_profile(),
        target,
        None,
    )
    .map(|(object, _)| object)
}

/// Linux System V scalar TrapProbe emission: ordinary-language units with
/// reason-carrying trap branches (`mn_typed_trap`) for the authenticated
/// trap observation ELF.  Never used for production language-edges wrappers.
pub fn emit_language_foreign_unit_elf_trap_probe_with(
    unit: &MirModule,
    environment: Option<&ace_foreign_contract::manual::AdmittedForeign>,
    lang_err: bool,
) -> Result<UnitObject, MnError> {
    emit_unit_coff_mode(
        unit,
        environment,
        None,
        lower::LowerMode::TrapProbe,
        false,
        TargetDesc::LINUX_X86_64,
        None,
        lang_err,
    )
    .map(|(object, _)| object)
}

/// PLAN-1000 F-1000-01 (owner option a): the trap-probe observation build
/// of one unit — the production `Numeric` lowering with reason-carrying
/// trap branches (`mn_typed_trap` import, resolved by the typed-entry
/// runtime at the probe link). Probe objects are never cached, never
/// published and never production artifacts; only `MnDriver::trap_probe`
/// links and runs them.
pub fn emit_unit_coff_trap_probe(unit: &MirModule) -> Result<UnitObject, MnError> {
    emit_unit_coff_impl(
        unit,
        None,
        None,
        lower::LowerMode::TrapProbe,
        false,
        TargetDesc::WINDOWS_X86_64,
        None,
    )
    .map(|(object, _)| object)
}

pub fn emit_foreign_unit_coff(
    unit: &MirModule,
    environment: &ace_foreign_contract::manual::AdmittedForeign,
) -> Result<UnitObject, MnError> {
    emit_unit_coff_impl(
        unit,
        Some(environment),
        None,
        lower::LowerMode::Numeric,
        false,
        TargetDesc::WINDOWS_X86_64,
        None,
    )
    .map(|(object, _)| object)
}

/// Keep the exact output reservation through the caller's cache handoff.
pub fn emit_foreign_unit_coff_reserved(
    unit: &MirModule,
    environment: &ace_foreign_contract::manual::AdmittedForeign,
    resources: &ace_source_query::resources::Resources,
) -> Result<(UnitObject, ace_source_query::resources::Reservation), MnError> {
    let (object, reservation) = emit_unit_coff_impl(
        unit,
        Some(environment),
        Some(resources),
        lower::LowerMode::Numeric,
        false,
        TargetDesc::WINDOWS_X86_64,
        None,
    )?;
    Ok((object, reservation.expect("host-backed COFF reservation")))
}

#[path = "coff_buffer.rs"]
mod coff_buffer;

/// Conservative bound of the Cranelift emit workspace (PLAN-938): the
/// ISA/object-module/context fixed cost (measured ~53 KiB for a minimal
/// scalar unit on the pinned cranelift; the base doubles it) plus
/// per-element allowances for the CLIF working set of a verified scalar
/// unit. Reserved on the shared staging account BEFORE `make_isa` and held
/// through the whole window (merged into the returned COFF reservation).
fn codegen_workspace_bound(unit: &MirModule) -> Option<usize> {
    let f = unit.funcs.first()?;
    let instrs: usize = f.blocks.iter().map(|b| b.instrs.len()).sum();
    let bound = 96usize << 10;
    let bound = bound.checked_add(instrs.checked_mul(1024)?)?;
    let bound = bound.checked_add(f.blocks.len().checked_mul(1024)?)?;
    let bound = bound.checked_add(unit.imports.len().checked_mul(2048)?)?;
    let bound = bound.checked_add(unit.types.len().checked_mul(256)?)?;
    let bound = bound.checked_add(unit.consts.len().checked_mul(256)?)?;
    bound.checked_add(f.slots.len().checked_mul(64)?)
}

fn emit_unit_coff_impl(
    unit: &MirModule,
    environment: Option<&ace_foreign_contract::manual::AdmittedForeign>,
    resources: Option<&ace_source_query::resources::Resources>,
    mode: lower::LowerMode,
    console: bool,
    target: TargetDesc,
    sched: Option<&lower::SchedCtx>,
) -> Result<(UnitObject, Option<ace_source_query::resources::Reservation>), MnError> {
    emit_unit_coff_mode(
        unit,
        environment,
        resources,
        mode,
        console,
        target,
        sched,
        false,
    )
}

/// `emit_unit_coff_impl` with the language-error flag of PLAN-1170 T-03
/// (D-1170-04): `lang_err` says the PROGRAM carries error edges and this is
/// the ordinary-language route — only then does the lowered unit propagate
/// failures through the link's language-error record. Every frozen door
/// passes `false` and emits exactly as before.
#[allow(clippy::too_many_arguments)]
fn emit_unit_coff_mode(
    unit: &MirModule,
    environment: Option<&ace_foreign_contract::manual::AdmittedForeign>,
    resources: Option<&ace_source_query::resources::Resources>,
    mode: lower::LowerMode,
    console: bool,
    target: TargetDesc,
    sched: Option<&lower::SchedCtx>,
    lang_err: bool,
) -> Result<(UnitObject, Option<ace_source_query::resources::Reservation>), MnError> {
    if sched.is_some() {
        admit_sched_unit(unit)?;
    } else if console && mode != lower::LowerMode::Stateful {
        admit_console_unit(unit)?;
    } else if let Some(environment) = environment {
        if environment.manifest().target != target.triple()
            && environment.source_declarations_ref().iter().any(|decl| {
                decl.resource().is_some_and(|sig| {
                    sig.has_by_value_record() || sig.general_callbacks || sig.async_completion
                })
            })
        {
            return Err(MnError::Unsupported(
                "foreign.target",
                "foreign provider and native object targets differ".into(),
            ));
        }
        admit_unit_shape(unit, mode)?;
        if let Some(resources) = resources {
            crate::foreign_lower::admit_reserved(unit, environment, resources)?;
        } else {
            crate::foreign_lower::admit(unit, environment)
                .map_err(|e| MnError::Unsupported("foreign.authority", e))?;
        }
        if mode == lower::LowerMode::Language {
            admit_language_host_calls(unit)?;
        }
    } else {
        admit_unit_in_mode(unit, mode)?;
        // PLAN-1163 (T-03): the language lane's host-call door — every live
        // HostCall must index a declared console/1 import the shared
        // av-core host contract knows, and any PlatformCall must resolve
        // through the frozen platform op table (the platform shim object
        // is linked by the caller when present).
        if mode == lower::LowerMode::Language {
            admit_language_host_calls(unit)?;
        }
    }
    let mut workspace = match resources {
        Some(resources) => {
            let bound = codegen_workspace_bound(unit).ok_or_else(|| {
                MnError::Resource("codegen-memory", "workspace bound overflow".into())
            })?;
            Some(
                resources
                    .reserve(ace_source_query::resources::Charge::staging(bound))
                    .map_err(|e| MnError::Resource("codegen-memory", e.to_string()))?,
            )
        }
        None => None,
    };
    let f = &unit.funcs[0];
    let isa = if mode == lower::LowerMode::Stateful && crate::acmod::release::active() {
        crate::acmod::release::isa()?
    } else {
        make_isa_for_target(target)?
    };
    let conv = isa.default_call_conv();
    let obj_name = format!("mn8-{}", f.name);
    let builder = ObjectBuilder::new(isa, obj_name, default_libcall_names())
        .map_err(|e| MnError::Backend(format!("object builder: {e}")))?;
    let mut om = ObjectModule::new(builder);

    // PLAN-1040: the trap exit import is target-chosen — Windows keeps
    // `ExitProcess`; the Linux target calls the raw `mn_exit` stub of the
    // linux support object (`exit_group`), never a CRT exit.
    let exit_import = target.exit_import();
    let exit_id = om
        .declare_function(exit_import, Linkage::Import, &exit_sig_for(conv))
        .map_err(|e| MnError::Backend(format!("declare {exit_import}: {e}")))?;

    // Imports first: logical symbols per the scheme.
    let mut import_ids = Vec::with_capacity(unit.imports.len());
    let mut import_syms = Vec::with_capacity(unit.imports.len());
    for (ii, imp) in unit.imports.iter().enumerate() {
        // A table call has no imported object symbol. Leave its MIR index
        // reserved so other call indices remain unchanged.
        if stateful_age_import(mode, &imp.symbol) {
            import_ids.push(None);
            continue;
        }
        if sched.is_some() && imp.symbol.starts_with("__sched_") {
            let inert = format!("mn.sched.inert.{ii}");
            let id = om
                .declare_function(&inert, Linkage::Import, &Signature::new(conv))
                .map_err(|e| MnError::Backend(format!("declare inert import {ii}: {e}")))?;
            import_ids.push(Some(id));
            continue;
        }
        let logical = symbols::import_symbol(&unit.owner, &imp.symbol)?;
        // PLAN-1163: the language lane admits the Unit no-return shape on
        // every import signature, exactly like the unit's own entry.
        // PLAN-1165: the stateful lane threads the leading state word
        // through every callee signature.
        let sig = if mode == lower::LowerMode::Stateful {
            cranelift_sig_of_stateful(unit, imp.sig, conv)?
        } else if mode.allows_unit_result(conv) || environment.is_some() {
            cranelift_sig_of_language(unit, imp.sig, conv)?
        } else {
            cranelift_sig_of_for(unit, imp.sig, conv)?
        };
        let id = om
            .declare_function(&logical, Linkage::Import, &sig)
            .map_err(|e| MnError::Backend(format!("declare import {}: {e}", logical)))?;
        import_ids.push(Some(id));
        import_syms.push((imp.symbol.clone(), logical));
    }
    for block in &f.blocks {
        for instruction in &block.instrs {
            if let ace_av_core::mir::MirInstr::ForeignCall { declaration, .. } = instruction {
                let item = (
                    format!("foreign:{}:{}", declaration.logical, declaration.digest()),
                    declaration.function.symbol.clone(),
                );
                if !import_syms.contains(&item) {
                    import_syms.push(item);
                }
                if let Some(context) = &declaration.context_symbol {
                    let item = (
                        format!("foreign-context:{}", declaration.logical),
                        context.clone(),
                    );
                    if !import_syms.contains(&item) {
                        import_syms.push(item);
                    }
                }
                let has_out_bytes = declaration.resource().is_some_and(|r| {
                    r.params
                        .iter()
                        .any(|p| matches!(p, ace_foreign_contract::resource::ResKind::OutBytes))
                });
                let has_owned_bytes = declaration.resource().is_some_and(|r| {
                    r.wide_scalars
                        || r.owned_bytes
                        || r.repr_c
                        || r.typed_handles
                        || r.structured_error.is_some()
                        || r.general_callbacks
                        || r.typed_slices
                        || r.async_completion
                });
                if let Some(res) = declaration.resource() {
                    let mut push_drop = |def: &ace_foreign_contract::resource::OpaqueHandleDef| {
                        if let Some(ref sym) = def.drop_symbol {
                            let item = (
                                format!("foreign-drop:{}:{}", declaration.provider, sym),
                                sym.clone(),
                            );
                            if !import_syms.contains(&item) {
                                import_syms.push(item);
                            }
                        }
                    };
                    for p in &res.params {
                        if let ace_foreign_contract::resource::ResKind::TypedHandle {
                            def, ..
                        } = p
                        {
                            push_drop(def);
                        }
                    }
                    match &res.form {
                        ace_foreign_contract::resource::ResourceForm::Pure {
                            ret: ace_foreign_contract::resource::ResOut::TypedHandle(def),
                        }
                        | ace_foreign_contract::resource::ResourceForm::Fallible {
                            out: Some(ace_foreign_contract::resource::ResOut::TypedHandle(def)),
                            ..
                        } => push_drop(def),
                        _ => {}
                    }
                }
                if matches!(
                    declaration.function.form,
                    ace_foreign_contract::FnForm::Fallible { .. }
                ) || declaration
                    .params()
                    .contains(&ace_foreign_contract::LaneKind::Bool)
                    || declaration.result() == ace_foreign_contract::LaneKind::Bool
                    || has_out_bytes
                    || has_owned_bytes
                {
                    let item = ("foreign-status-runtime/1".into(), "ace_foreign_fail".into());
                    if !import_syms.contains(&item) {
                        import_syms.push(item);
                    }
                }
                if has_out_bytes {
                    for sym in ["ace_foreign_out_acquire", "ace_foreign_out_commit"] {
                        let item = ("foreign-status-runtime/1".into(), sym.into());
                        if !import_syms.contains(&item) {
                            import_syms.push(item);
                        }
                    }
                }
            }
        }
    }
    // A bare Trace instruction without a matching table import still needs
    // its runtime symbol (verify admits trace via capability; the unit
    // split copies only declared imports).
    let mut trace_ids: Vec<(String, cranelift_module::FuncId)> = Vec::new();
    for sym in ["hir.test.mark_a", "hir.test.mark_b"] {
        let uses = f.blocks.iter().any(|b| {
            b.instrs
                .iter()
                .any(|i| matches!(i, ace_av_core::mir::MirInstr::Trace { event } if event_symbol(*event) == sym))
        });
        if uses && !unit.imports.iter().any(|i| i.symbol == sym) {
            let sig = trace_sig();
            let id = om
                .declare_function(sym, Linkage::Import, &sig)
                .map_err(|e| MnError::Backend(format!("declare {sym}: {e}")))?;
            trace_ids.push((sym.to_string(), id));
        }
    }

    let fn_sig = if mode == lower::LowerMode::Stateful {
        cranelift_sig_of_stateful(unit, f.sig, conv)?
    } else if mode.allows_unit_result(conv) || environment.is_some() {
        cranelift_sig_of_language(unit, f.sig, conv)?
    } else {
        cranelift_sig_of_for(unit, f.sig, conv)?
    };
    let symbol = symbols::function_symbol(&unit.owner, &f.name);
    let fid = om
        .declare_function(&symbol, Linkage::Export, &fn_sig)
        .map_err(|e| MnError::Backend(format!("declare {symbol}: {e}")))?;

    // PLAN-947: console units with a live host call target the console
    // shim import (resolved by the shim object at the console link).
    // PLAN-1163: the language lane shares the same host-call emission, so
    // its units declare the shim under `Language` mode too.
    let console_write = if console || sched.is_some() || mode == lower::LowerMode::Language {
        let uses_host = f.blocks.iter().any(|b| {
            b.instrs
                .iter()
                .any(|i| matches!(i, ace_av_core::mir::MirInstr::HostCall { .. }))
        });
        if uses_host {
            let sig = Signature {
                call_conv: conv,
                params: vec![
                    AbiParam::new(cranelift_codegen::ir::types::I32),
                    AbiParam::new(cranelift_codegen::ir::types::I64),
                    AbiParam::new(cranelift_codegen::ir::types::I64),
                ],
                returns: vec![AbiParam::new(cranelift_codegen::ir::types::I32)],
            };
            let id = om
                .declare_function(crate::config::CONSOLE_WRITE_SYMBOL, Linkage::Import, &sig)
                .map_err(|e| {
                    MnError::Backend(format!(
                        "declare {}: {e}",
                        crate::config::CONSOLE_WRITE_SYMBOL
                    ))
                })?;
            Some(id)
        } else {
            None
        }
    } else {
        None
    };

    let mut ctx = om.make_context();
    ctx.func.signature = fn_sig;
    lower::emit_function_with(
        unit,
        &mut om,
        fid,
        &import_ids,
        &trace_ids,
        exit_id,
        &mut ctx,
        // PLAN-961: the source lane emits in Numeric mode (the Legacy
        // surface plus the numeric carriers/ops — identical objects for
        // numeric-free programs). PLAN-1000: the trap probe passes
        // `TrapProbe` — the same value surface, reason-carrying traps.
        // PLAN-947: the console lane passes `Console` with the shim ref.
        mode,
        console_write,
        conv,
        sched,
        lang_err,
    )
    .map_err(|e| MnError::Backend(e))?;
    prepare_elf_data(target, &mut ctx);
    // D-1167-03 diagnostic: the CLIF body size before define_function — the
    // lane's CodeTooLarge is regalloc2's virtual-register ceiling, so value
    // count (not MIR instruction count) is the number that matters.
    if std::env::var("ACE_DUMP_MIR").is_ok() {
        let func = &ctx.func;
        let insts: usize = func
            .layout
            .blocks()
            .map(|b| func.layout.block_insts(b).count())
            .sum();
        eprintln!(
            "ZZCLIF fn {} values={} insts={} blocks={} slots={}",
            symbol,
            func.dfg.values().len(),
            insts,
            func.layout.blocks().count(),
            func.sized_stack_slots.len(),
        );
    }
    om.define_function(fid, &mut ctx)
        .map_err(|e| MnError::Backend(format!("define {symbol}: {e:?}")))?;

    let product = om.finish();
    let (bytes, reservation) = coff_buffer::emit(&product.object, resources)?;
    if target == TargetDesc::LINUX_AARCH64 {
        ace_av::elf_admission::check_elf_unit(&bytes, target.elf_machine(), Some(&symbol))
            .map_err(|e| MnError::Admit("elf", e.to_string()))?;
    }
    // The emit workspace's ticket joins the output ticket in ONE account
    // entry (no release/reacquire gap); the caller holds both through its
    // cache handoff.
    let reservation = match (workspace.take(), reservation) {
        (Some(workspace), Some(output)) => Some(
            workspace
                .merge(output)
                .map_err(|e| MnError::Resource("codegen-memory", e.to_string()))?,
        ),
        (Some(workspace), None) => Some(workspace),
        (None, reservation) => reservation,
    };
    Ok((
        UnitObject {
            symbol,
            bytes,
            imports: import_syms,
        },
        reservation,
    ))
}

fn trace_sig() -> Signature {
    Signature {
        call_conv: WINCALL,
        params: vec![],
        returns: vec![AbiParam::new(cranelift_codegen::ir::types::I32)],
    }
}

pub(crate) fn event_symbol(e: ace_av_core::mir::TraceEvent) -> &'static str {
    match e {
        ace_av_core::mir::TraceEvent::MarkA => "hir.test.mark_a",
        ace_av_core::mir::TraceEvent::MarkB => "hir.test.mark_b",
    }
}

/// The startup wrapper object: `ac_start` calls the entry function and
/// forwards its i32 result BIT-EXACT to `ExitProcess` (observers compare
/// the full 32-bit exit code). Emitted per request — it is not a cached
/// unit artifact (contract-decision §8 note).
pub fn emit_wrapper_coff(entry_symbol: &str) -> Result<Vec<u8>, MnError> {
    emit_wrapper_coff_impl(entry_symbol, None, None).map(|(bytes, _)| bytes)
}

/// PLAN-1170 T-03 (D-1170-04): the startup wrapper of an ordinary-language
/// program that carries error edges — before the entry runs the text
/// runtime's per-operation trace is switched off (the uncaught-error marker
/// must be the run's first stderr line), and after the entry returned the
/// wrapper calls `mn_lang_error_report` (an uncaught failure prints the
/// marker line and exits 70; a clear record returns) and then forwards the
/// i32 result as `emit_wrapper_coff` does.
pub fn emit_wrapper_coff_lang_error(entry_symbol: &str) -> Result<Vec<u8>, MnError> {
    emit_wrapper_coff_with(entry_symbol, None, None, true).map(|(bytes, _)| bytes)
}

/// A tiny object resolving the CRT/EH metadata symbols the no_std runtime
/// static libraries reference (`_fltused` from float codegen, the unwind
/// personality `__CxxFrameHandler3` from the prebuilt std's `.xdata`).
/// Neither is ever CALLED under panic=abort — definitions here let rust-lld
/// link the runtime libs while the PE keeps its frozen kernel32-only
/// import set (no CRT DLLs). Emitted only for links that carry a support
/// (runtime) library.
pub fn emit_crt_stub_coff() -> Result<Vec<u8>, MnError> {
    let isa = make_isa()?;
    let builder = ObjectBuilder::new(isa, "mn8-crt-stub", default_libcall_names())
        .map_err(|e| MnError::Backend(format!("object builder: {e}")))?;
    let mut om = ObjectModule::new(builder);
    let fltused = om
        .declare_data("_fltused", Linkage::Export, true, false)
        .map_err(|e| MnError::Backend(format!("declare _fltused: {e}")))?;
    let mut flt = cranelift_module::DataDescription::new();
    flt.define_zeroinit(4);
    om.define_data(fltused, &flt)
        .map_err(|e| MnError::Backend(format!("define _fltused: {e}")))?;
    let eh_sig = Signature {
        call_conv: WINCALL,
        params: vec![],
        returns: vec![],
    };
    let eh = om
        .declare_function("__CxxFrameHandler3", Linkage::Export, &eh_sig)
        .map_err(|e| MnError::Backend(format!("declare __CxxFrameHandler3: {e}")))?;
    let mut ctx = om.make_context();
    ctx.func.signature = eh_sig;
    {
        let mut fb_ctx = cranelift_frontend::FunctionBuilderContext::new();
        let mut fb = cranelift_frontend::FunctionBuilder::new(&mut ctx.func, &mut fb_ctx);
        let blk = fb.create_block();
        fb.switch_to_block(blk);
        fb.seal_block(blk);
        fb.ins().return_(&[]);
        fb.finalize();
    }
    om.define_function(eh, &mut ctx)
        .map_err(|e| MnError::Backend(format!("define __CxxFrameHandler3: {e}")))?;
    om.finish()
        .emit()
        .map_err(|e| MnError::Backend(format!("emit crt stub: {e}")))
}

/// Source request wrapper bytes retain their real memory reservation through
/// their last use, including file-write failures. The payload drops first.
pub struct ReservedWrapper {
    bytes: Vec<u8>,
    _allocation: ace_source_query::resources::Reservation,
}
impl ReservedWrapper {
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}
pub fn emit_wrapper_coff_reserved(
    entry_symbol: &str,
    resources: &ace_source_query::resources::Resources,
) -> Result<ReservedWrapper, MnError> {
    let (bytes, allocation) = emit_wrapper_coff_impl(entry_symbol, Some(resources), None)?;
    Ok(ReservedWrapper {
        bytes,
        _allocation: allocation.expect("reserved wrapper output"),
    })
}
/// Conservative bound of the startup wrapper's Cranelift window: the same
/// fixed ISA/object-module/context cost as the unit emit (measured ~53 KiB,
/// base doubled) plus slack for the fixed two-import function shape
/// (PLAN-938; the wrapper is emitted per request, never cached).
const WRAPPER_WORKSPACE_BOUND: usize = (96 << 10) + (8 << 10);

fn emit_wrapper_coff_impl(
    entry_symbol: &str,
    resources: Option<&ace_source_query::resources::Resources>,
    program: Option<&MirModule>,
) -> Result<(Vec<u8>, Option<ace_source_query::resources::Reservation>), MnError> {
    emit_wrapper_coff_with(entry_symbol, resources, program, false)
}

fn emit_wrapper_coff_with(
    entry_symbol: &str,
    resources: Option<&ace_source_query::resources::Resources>,
    program: Option<&MirModule>,
    // PLAN-1170 T-03: report an uncaught language error after the entry.
    lang_error: bool,
) -> Result<(Vec<u8>, Option<ace_source_query::resources::Reservation>), MnError> {
    let mut workspace = match resources {
        Some(resources) => Some(
            resources
                .reserve(ace_source_query::resources::Charge::staging(
                    WRAPPER_WORKSPACE_BOUND,
                ))
                .map_err(|e| MnError::Resource("codegen-memory", e.to_string()))?,
        ),
        None => None,
    };
    let isa = make_isa()?;
    let builder = ObjectBuilder::new(isa, "mn8-ac-start", default_libcall_names())
        .map_err(|e| MnError::Backend(format!("object builder: {e}")))?;
    let mut om = ObjectModule::new(builder);
    let entry_sig = trace_sig(); // zero-param i32 — the frozen entry contract
    let entry_id = om
        .declare_function(entry_symbol, Linkage::Import, &entry_sig)
        .map_err(|e| MnError::Backend(format!("declare entry {entry_symbol}: {e}")))?;
    let mut initializers = Vec::new();
    if let Some(program) = program {
        for (index, global) in program.globals.iter().enumerate() {
            let symbol = symbols::global_symbol(&program.owner, index as u32);
            let id = om
                .declare_data(&symbol, Linkage::Export, true, false)
                .map_err(|error| MnError::Backend(format!("declare {symbol}: {error}")))?;
            let size = scalar_global_carrier(program.types.get(global.ty as usize))
                .expect("checked scalar global")
                .bytes() as usize;
            let mut storage = cranelift_module::DataDescription::new();
            storage.define_zeroinit(size);
            storage.set_align(size as u64);
            om.define_data(id, &storage)
                .map_err(|error| MnError::Backend(format!("define {symbol}: {error}")))?;
        }
        for &index in &program.init {
            let symbol =
                symbols::function_symbol(&program.owner, &program.funcs[index as usize].name);
            let id = om
                .declare_function(&symbol, Linkage::Import, &entry_sig)
                .map_err(|error| MnError::Backend(format!("declare {symbol}: {error}")))?;
            initializers.push(id);
        }
    }
    let exit_id = om
        .declare_function("ExitProcess", Linkage::Import, &exit_sig())
        .map_err(|e| MnError::Backend(format!("declare ExitProcess: {e}")))?;
    let start_sig = Signature {
        call_conv: WINCALL,
        params: vec![],
        returns: vec![],
    };
    // PLAN-1170 T-03: the language-error helpers a wrapper of an error-edge
    // program links (the text trace switch + the report).
    let (ops_id, report_id) = if lang_error {
        let ops_sig = Signature {
            call_conv: WINCALL,
            params: vec![AbiParam::new(ir::types::I32)],
            returns: vec![],
        };
        let ops_id = om
            .declare_function(
                crate::console::LANG_TRACE_OPS_SYMBOL,
                Linkage::Import,
                &ops_sig,
            )
            .map_err(|e| {
                MnError::Backend(format!(
                    "declare {}: {e}",
                    crate::console::LANG_TRACE_OPS_SYMBOL
                ))
            })?;
        let report_id = om
            .declare_function(
                crate::console::LANG_ERROR_REPORT_SYMBOL,
                Linkage::Import,
                &start_sig,
            )
            .map_err(|e| {
                MnError::Backend(format!(
                    "declare {}: {e}",
                    crate::console::LANG_ERROR_REPORT_SYMBOL
                ))
            })?;
        (Some(ops_id), Some(report_id))
    } else {
        (None, None)
    };
    let start_id = om
        .declare_function(START_SYMBOL, Linkage::Export, &start_sig)
        .map_err(|e| MnError::Backend(format!("declare {}: {e}", START_SYMBOL)))?;
    let mut ctx = om.make_context();
    ctx.func.signature = start_sig;
    {
        let mut fb_ctx = cranelift_frontend::FunctionBuilderContext::new();
        let mut fb = cranelift_frontend::FunctionBuilder::new(&mut ctx.func, &mut fb_ctx);
        let blk = fb.create_block();
        fb.switch_to_block(blk);
        fb.seal_block(blk);
        let entry_ref = om.declare_func_in_func(entry_id, &mut fb.func);
        let exit_ref = om.declare_func_in_func(exit_id, &mut fb.func);
        let ops_ref = ops_id.map(|id| om.declare_func_in_func(id, &mut fb.func));
        let report_ref = report_id.map(|id| om.declare_func_in_func(id, &mut fb.func));
        for initializer in initializers {
            let callee = om.declare_func_in_func(initializer, fb.func);
            fb.ins().call(callee, &[]);
        }
        if let Some(ops_ref) = ops_ref {
            // The uncaught-error marker must be the run's FIRST stderr line
            // (the worker's `lang.error` transport reads no further): the
            // per-operation text trace is off before the entry runs.
            let off = fb.ins().iconst(ir::types::I32, 0);
            fb.ins().call(ops_ref, &[off]);
        }
        let call = fb.ins().call(entry_ref, &[]);
        let result = fb.inst_results(call)[0];
        if let Some(report_ref) = report_ref {
            // An uncaught language error ends the process here (exit 70 +
            // the marker line); a clear record returns.
            fb.ins().call(report_ref, &[]);
        }
        fb.ins().call(exit_ref, &[result]);
        fb.ins().return_(&[]);
        fb.finalize();
    }
    om.define_function(start_id, &mut ctx)
        .map_err(|e| MnError::Backend(format!("define {}: {e}", START_SYMBOL)))?;
    let product = om.finish();
    if resources.is_some() {
        // The workspace ticket joins the wrapper's output ticket in ONE
        // account entry, held through the wrapper bytes' last use.
        let (bytes, reservation) = coff_buffer::emit(&product.object, resources)?;
        let reservation = match (workspace.take(), reservation) {
            (Some(workspace), Some(output)) => Some(
                workspace
                    .merge(output)
                    .map_err(|e| MnError::Resource("codegen-memory", e.to_string()))?,
            ),
            (Some(workspace), None) => Some(workspace),
            (None, reservation) => reservation,
        };
        Ok((bytes, reservation))
    } else {
        // Preserve the original legacy wrapper path and its acceptance.
        product
            .emit()
            .map(|bytes| (bytes, None))
            .map_err(|e| MnError::Backend(format!("emit wrapper: {e}")))
    }
}
