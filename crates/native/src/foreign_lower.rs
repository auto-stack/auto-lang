//! PLAN-938 public physical signature projection at the actual native call site.
use ace_foreign_contract::{
    manual::{AdmittedForeign, SourceDecl},
    FnForm, LaneKind,
};
use cranelift_codegen::{
    ir::{types, AbiParam, Signature},
    isa::CallConv,
};
pub fn emitter_identity() -> String {
    format!(
        "ace-native-foreign/1+ace-native/{}+cranelift/{}",
        env!("CARGO_PKG_VERSION"),
        cranelift_codegen::VERSION
    )
}

/// Source host composition uses the ordinary fact-driven product entry and the
/// ONE shared HIR→MIR lowering. There is no wrapper-level substitute call.
pub fn compile_source_units(
    source: &str,
    module: &str,
    capabilities: &[String],
    environment: &AdmittedForeign,
    session: &mut ace_source_query::SourceQuerySession,
) -> Result<
    (
        ace_source_query::ProductCompile,
        Vec<ace_av_core::mir::MirModule>,
    ),
    String,
> {
    session.set_foreign(Some(environment.clone()));
    let package = session.package().to_string();
    let owner = session.module().to_string();
    // PLAN-939: a manifest carrying RESOURCE entries compiles in the
    // text-record domain and lowers through the owned-profile shared
    // entry (str views + nominal records live there); scalar manifests
    // keep the exact 938 product and lowering path.
    let uses_auto_language = environment
        .source_declarations_ref()
        .iter()
        .any(|d| d.resource().is_some_and(|r| r.general_callbacks || r.contains_cstr()));
    let uses_aggregates = environment
        .source_declarations_ref()
        .iter()
        .any(|d| {
            d.resource().is_some_and(|r| {
                r.wide_scalars
                    || r.owned_bytes
                    || r.repr_c
                    || r.typed_handles
                    || r.structured_error.is_some()
                    || r.general_callbacks
                    || r.typed_slices
                    || r.async_completion
            })
        });
    let resource_manifest = environment
        .source_declarations_ref()
        .iter()
        .any(|d| d.resource().is_some());
    let (product, mir) = if uses_auto_language {
        let product = ace_source_query::compile_auto_foreign_product(
            source,
            module,
            capabilities,
            &package,
            &owner,
            session,
        )
        .map_err(|ds| format!("source: {ds:?}"))?;
        let mir = ace_lowering::lower_checked_auto_language(&product.compiled.checked, "d_main", 0)
            .map_err(|e| format!("shared lowering: {e:?}"))?;
        (product, mir)
    } else if uses_aggregates {
        let product = ace_source_query::compile_aggregates_product(
            source,
            module,
            capabilities,
            &package,
            &owner,
            session,
        )
        .map_err(|ds| format!("source: {ds:?}"))?;
        let mir = ace_lowering::hir_adapter::lower_checked_closures(
            &product.compiled.checked,
            "d_main",
            ace_av_core::contract::fnv1a64(source.as_bytes()),
        )
        .map_err(|e| format!("shared lowering: {e:?}"))?;
        (product, mir)
    } else if resource_manifest {
        let product = ace_source_query::compile_text_record_product(
            source,
            module,
            capabilities,
            &package,
            &owner,
            session,
        )
        .map_err(|ds| format!("source: {ds:?}"))?;
        let mir = ace_lowering::hir_adapter::lower_checked_owned(
            &product.compiled.checked,
            "d_main",
            ace_av_core::contract::fnv1a64(source.as_bytes()),
        )
        .map_err(|e| format!("shared lowering: {e:?}"))?;
        (product, mir)
    } else {
        let product = ace_source_query::compile_scalar_product(
            source,
            module,
            capabilities,
            &package,
            &owner,
            session,
        )
        .map_err(|ds| format!("source: {ds:?}"))?;
        let mir = ace_lowering::hir_adapter::lower_checked(
            &product.compiled.checked,
            "d_main",
            ace_av_core::contract::fnv1a64(source.as_bytes()),
        )
        .map_err(|e| format!("shared lowering: {e:?}"))?;
        (product, mir)
    };
    ace_av_core::mir_verify::verify_mir(&mir).map_err(|e| format!("shared MIR: {e:?}"))?;
    let units = ace_av::cache::split_units(&mir)?;
    // F-967-COFF-CB disposition (PLAN-967 T-13): the whole-module split
    // path is the delivered SCALAR (938) entrance. A resource manifest
    // carrying a CALLBACK lane on this path lowers a trampoline whose
    // cross-unit linkage the split does not produce (differential probe:
    // garbage where the per-function session lane is green) — fail
    // CLOSED with a named rejection pointing at the delivered entrance
    // instead of emitting a broken caller.
    if resource_manifest {
        let callback_lane = units.iter().any(|u| {
            u.funcs.iter().any(|f| {
                f.blocks.iter().any(|b| {
                    b.instrs.iter().any(|i| {
                        matches!(i, ace_av_core::mir::MirInstr::ForeignCall { callbacks, .. } if !callbacks.is_empty())
                    })
                })
            })
        });
        if callback_lane {
            return Err(
                "foreign.callback-lane: callback-carrying resource manifests run on the per-function session lane (the delivered 939 entrance), not the whole-module split path".into(),
            );
        }
    }
    for unit in &units {
        admit(unit, environment)?;
    }
    Ok((product, units))
}

pub fn signature(declaration: &SourceDecl) -> Result<Signature, String> {
    signature_with(declaration, CallConv::WindowsFastcall)
}

pub fn signature_with(declaration: &SourceDecl, conv: CallConv) -> Result<Signature, String> {
    let abi = default_abi_for_conv(conv);
    signature_for_abi(declaration, conv, abi)
}

pub fn signature_for_abi(
    declaration: &SourceDecl,
    conv: CallConv,
    abi: ace_foreign_contract::plan::ProviderAbi,
) -> Result<Signature, String> {
    declaration.validate()?;
    if let Some(res) = declaration.resource() {
        return resource_signature_for_abi(res, conv, abi);
    }
    let physical = |lane| {
        if lane == LaneKind::Bool {
            types::I8
        } else {
            types::I32
        }
    };
    let mut signature = Signature::new(conv);
    if matches!(
        declaration.function.form,
        FnForm::Fallible { ctx: Some(_), .. }
    ) {
        signature.params.push(AbiParam::new(types::I64));
    }
    signature.params.extend(
        declaration
            .params()
            .iter()
            .map(|k| AbiParam::new(physical(*k))),
    );
    if matches!(declaration.function.form, FnForm::Fallible { .. }) {
        signature.params.push(AbiParam::new(types::I64));
        signature.returns.push(AbiParam::new(types::I32));
    } else {
        signature
            .returns
            .push(AbiParam::new(physical(declaration.result())));
    }
    Ok(signature)
}

/// PLAN-939 physical resource signature (Windows x64): pointer lanes are
/// I64; the view pair is (ptr, u64 len); the callback lane is an I64 fn
/// pointer whose ctx value is the SIGN-EXTENDED i32 seed param adjacent to
/// it; handles cross as I64; the fallible form appends the trailing out
/// pointer and returns the i32 status.
pub fn resource_signature(
    res: &ace_foreign_contract::resource::ResourceSig,
) -> Result<Signature, String> {
    resource_signature_with(res, CallConv::WindowsFastcall)
}

use ace_foreign_contract::aggregate::{classify, Lane, LinuxCall, Pass};
use ace_foreign_contract::plan::ProviderAbi;

pub(crate) fn default_abi_for_conv(conv: CallConv) -> ProviderAbi {
    match conv {
        CallConv::WindowsFastcall => ProviderAbi::Win64,
        _ => ProviderAbi::SysV,
    }
}

pub(crate) fn aggregate_call_for_abi(
    res: &ace_foreign_contract::resource::ResourceSig,
    conv: CallConv,
    abi: ProviderAbi,
) -> Result<Option<LinuxCall>, String> {
    match (conv, abi) {
        (CallConv::WindowsFastcall, ProviderAbi::Win64) => Ok(None),
        (CallConv::SystemV, ProviderAbi::SysV | ProviderAbi::Aapcs64) => LinuxCall::plan(abi, res),
        _ if res.has_by_value_record() => {
            Err("foreign.abi: unsupported aggregate convention".into())
        }
        _ => Ok(None),
    }
}

pub(crate) fn eightbyte_ty(lane: Lane) -> types::Type {
    match lane {
        Lane::Gp => types::I64,
        Lane::Fp => types::F64,
        Lane::Single => types::F32,
    }
}

pub(crate) fn lane_step(lane: Lane) -> i32 {
    match lane {
        Lane::Single => 4,
        Lane::Gp | Lane::Fp => 8,
    }
}

pub(crate) fn is_aapcs64_hfa(
    def: &ace_foreign_contract::resource::CStructDef,
) -> Result<bool, String> {
    Ok(matches!(
        classify(ProviderAbi::Aapcs64, def, false)?,
        Pass::Registers(lanes) if lanes.first().is_some_and(|l| *l != Lane::Gp)
    ))
}

pub fn resource_signature_with(
    res: &ace_foreign_contract::resource::ResourceSig,
    conv: CallConv,
) -> Result<Signature, String> {
    resource_signature_for_abi(res, conv, default_abi_for_conv(conv))
}

pub fn resource_signature_for_abi(
    res: &ace_foreign_contract::resource::ResourceSig,
    conv: CallConv,
    abi: ProviderAbi,
) -> Result<Signature, String> {
    use ace_foreign_contract::resource::{win64_is_register_sized, ResKind, ResOut, ResourceForm};
    res.validate()?;
    let aggregate = aggregate_call_for_abi(res, conv, abi)?;
    let arm = abi == ProviderAbi::Aapcs64;
    let mut signature = Signature::new(conv);
    let win64_reg_ty = |sz: u32| -> types::Type {
        match sz {
            1 => types::I8,
            2 => types::I16,
            4 => types::I32,
            8 => types::I64,
            _ => unreachable!("win64_is_register_sized covers 1|2|4|8"),
        }
    };
    let mut indirect_ret = false;
    if !res.async_completion {
        if let ResourceForm::Pure {
            ret: ResOut::RecVal(def),
        } = &res.form
        {
            let layout = def.layout()?;
            if aggregate.as_ref().map_or_else(
                || !win64_is_register_sized(layout.size),
                |call| call.result == Some(Pass::Indirect),
            ) {
                indirect_ret = true;
                if arm {
                    // AAPCS64 passes indirect result buffer address in x8 (never x0).
                    signature.params.push(AbiParam::special(
                        types::I64,
                        cranelift_codegen::ir::ArgumentPurpose::StructReturn,
                    ));
                } else {
                    signature.params.push(AbiParam::new(types::I64));
                }
            }
        }
    }
    if let ResourceForm::Fallible { ctx: Some(_), .. } = res.form {
        signature.params.push(AbiParam::new(types::I64));
    }
    let mut gp_used = 0usize;
    let mut fp_used = 0usize;
    for (i, p) in res.params.iter().enumerate() {
        let after_cb = i > 0 && matches!(res.params[i - 1], ResKind::Callback { ctx: true });
        match p {
            ResKind::I32 if after_cb => {
                signature.params.push(AbiParam::new(types::I64));
                gp_used = (gp_used + 1).min(8);
            }
            ResKind::I32 => {
                signature.params.push(AbiParam::new(types::I32));
                gp_used = (gp_used + 1).min(8);
            }
            ResKind::Bool => {
                signature.params.push(AbiParam::new(types::I8));
                gp_used = (gp_used + 1).min(8);
            }
            ResKind::ViewText | ResKind::ViewBytes | ResKind::OutBytes => {
                signature.params.push(AbiParam::new(types::I64));
                signature.params.push(AbiParam::new(types::I64));
                gp_used = (gp_used + 2).min(8);
            }
            ResKind::Rec { .. }
            | ResKind::RecPtr { .. }
            | ResKind::Handle { .. }
            | ResKind::TypedHandle { .. } => {
                signature.params.push(AbiParam::new(types::I64));
                gp_used = (gp_used + 1).min(8);
            }
            ResKind::RecVal(def) => {
                let sz = def.layout()?.size;
                if let Some(plan) = &aggregate {
                    if plan.args[i].reference {
                        // AAPCS64 B.4: pass pointer to caller-owned copy in GP/stack.
                        signature.params.push(AbiParam::new(types::I64));
                        gp_used = (gp_used + 1).min(8);
                    } else {
                        match &plan.args[i].place {
                            Pass::Registers(lanes) => {
                                for &lane in lanes {
                                    signature.params.push(AbiParam::new(eightbyte_ty(lane)));
                                    if lane == Lane::Gp {
                                        gp_used = (gp_used + 1).min(8);
                                    } else {
                                        fp_used = (fp_used + 1).min(8);
                                    }
                                }
                            }
                            Pass::Stack(words) if arm => {
                                // Cranelift AArch64 does not support StructArgument.
                                // Exhaust the applicable register bank per AAPCS64 C.2/C.11,
                                // then spill the eight-byte words sequentially onto the stack.
                                if is_aapcs64_hfa(def)? {
                                    for _ in fp_used..8 {
                                        signature.params.push(AbiParam::new(types::F64));
                                    }
                                    fp_used = 8;
                                    for _ in 0..*words {
                                        signature.params.push(AbiParam::new(types::F64));
                                    }
                                } else {
                                    for _ in gp_used..8 {
                                        signature.params.push(AbiParam::new(types::I64));
                                    }
                                    gp_used = 8;
                                    for _ in 0..*words {
                                        signature.params.push(AbiParam::new(types::I64));
                                    }
                                }
                            }
                            Pass::Stack(words) => signature.params.push(AbiParam::special(
                                types::I64,
                                cranelift_codegen::ir::ArgumentPurpose::StructArgument(
                                    *words as u32 * 8,
                                ),
                            )),
                            Pass::Indirect => {
                                unreachable!("indirect copy address uses reference=true")
                            }
                        }
                    }
                } else if win64_is_register_sized(sz) {
                    signature.params.push(AbiParam::new(win64_reg_ty(sz)));
                } else {
                    signature.params.push(AbiParam::new(types::I64));
                }
            }
            // PLAN-939 S07 typed-peer wide lanes (real physical forms:
            // element view = ptr + u64 element count; bare wide i64).
            ResKind::BufViewI64 => {
                signature.params.push(AbiParam::new(types::I64));
                signature.params.push(AbiParam::new(types::I64));
                gp_used = (gp_used + 2).min(8);
            }
            ResKind::I64 | ResKind::U64 => {
                signature.params.push(AbiParam::new(types::I64));
                gp_used = (gp_used + 1).min(8);
            }
            ResKind::U32 | ResKind::Char | ResKind::CEnum(_) => {
                signature.params.push(AbiParam::new(types::I32));
                gp_used = (gp_used + 1).min(8);
            }
            ResKind::F32 => {
                signature.params.push(AbiParam::new(types::F32));
                fp_used = (fp_used + 1).min(8);
            }
            ResKind::F64 => {
                signature.params.push(AbiParam::new(types::F64));
                fp_used = (fp_used + 1).min(8);
            }
            ResKind::Callback { .. } => {
                signature.params.push(AbiParam::new(types::I64));
                gp_used = (gp_used + 1).min(8);
            }
            ResKind::GeneralCallback(cb) => {
                signature.params.push(AbiParam::new(types::I64));
                gp_used = (gp_used + 1).min(8);
                if cb.userdata_pos.is_some() {
                    signature.params.push(AbiParam::new(types::I64));
                    gp_used = (gp_used + 1).min(8);
                }
            }
            ResKind::TypedSlice { .. } => {
                signature.params.push(AbiParam::new(types::I64));
                signature.params.push(AbiParam::new(types::I64));
                gp_used = (gp_used + 2).min(8);
            }
            ResKind::RawPtr { .. } => {
                signature.params.push(AbiParam::new(types::I64));
                gp_used = (gp_used + 1).min(8);
            }
        }
    }
    if res.async_completion {
        signature.params.push(AbiParam::new(types::I64));
        signature.params.push(AbiParam::new(types::I64));
        signature.params.push(AbiParam::new(types::I64));
        signature.returns.push(AbiParam::new(types::I32));
        return Ok(signature);
    }
    match &res.form {
        ResourceForm::Pure { ret } => match ret {
            ResOut::Void => {}
            ResOut::OwnedStr | ResOut::OwnedBytes => {
                signature.params.push(AbiParam::new(types::I64));
            }
            ResOut::RecVal(def) => {
                let sz = def.layout()?.size;
                if let Some(Pass::Registers(lanes)) =
                    aggregate.as_ref().and_then(|p| p.result.as_ref())
                {
                    signature
                        .returns
                        .extend(lanes.iter().map(|&lane| AbiParam::new(eightbyte_ty(lane))));
                    return Ok(signature);
                }
                if arm && indirect_ret {
                    // Cranelift AArch64 forbids return values alongside StructReturn (x8).
                    return Ok(signature);
                }
                // Both Win64 and SysV indirect returns echo the destination.
                let rty = if win64_is_register_sized(sz) {
                    win64_reg_ty(sz)
                } else {
                    types::I64
                };
                signature.returns.push(AbiParam::new(rty));
            }
            other => {
                signature.returns.push(AbiParam::new(match other {
                    ResOut::I32 | ResOut::U32 | ResOut::Char | ResOut::CEnum(_) => types::I32,
                    ResOut::Bool => types::I8,
                    ResOut::I64 | ResOut::U64 | ResOut::Handle { .. } | ResOut::TypedHandle(_) => {
                        types::I64
                    }
                    ResOut::F32 => types::F32,
                    ResOut::F64 => types::F64,
                    ResOut::Void | ResOut::OwnedStr | ResOut::OwnedBytes | ResOut::RecVal(_) => {
                        unreachable!()
                    }
                }));
            }
        },
        ResourceForm::Fallible { out, .. } => {
            // The value out is written through a trailing POINTER lane
            // (pointee width by the out lane); `out: None` (`Result<(), i32>`)
            // carries no out pointer.
            if out.is_some() {
                signature.params.push(AbiParam::new(types::I64));
            }
            signature.returns.push(AbiParam::new(types::I32));
        }
    }
    Ok(signature)
}

pub fn admit(
    unit: &ace_av_core::mir::MirModule,
    environment: &AdmittedForeign,
) -> Result<(), String> {
    ace_av_core::mir_verify::validate_mir(unit).map_err(|e| format!("foreign.mir: {e:?}"))?;
    admit_declarations(unit, environment)
}

/// Source scalar composition charges the real verifier's initialization
/// workspace to its shared staging pool, before bases/CFG/matrix allocation.
pub fn admit_reserved(
    unit: &ace_av_core::mir::MirModule,
    environment: &AdmittedForeign,
    resources: &ace_source_query::resources::Resources,
) -> Result<(), crate::MnError> {
    use ace_av_core::{contract::ResourceKind, mir_verify::MirVerifyError};
    use ace_source_query::resources::Charge;
    if unit.profile != ace_av_core::contract::AV_PROFILE
        && unit.profile != ace_av_core::contract::AV_OWNED_PROFILE
        && unit.profile != ace_av_core::contract::AV_CLOSURES_PROFILE
        && unit.profile != ace_av_core::contract::AV_COLLECTIONS_PROFILE
    {
        return Err(crate::MnError::Unsupported(
            "foreign.profile",
            "source foreign analysis admission requires the scalar or owned MIR profile".into(),
        ));
    }
    let mut analysis = resources
        .reserve(Charge::staging(0))
        .map_err(|e| crate::MnError::Resource("verify-memory", e.to_string()))?;
    ace_av_core::mir_verify::validate_mir_with_analysis_reservation(unit, |bytes| {
        analysis
            .resize(Charge::staging(bytes))
            .map_err(|e| MirVerifyError::Resource {
                kind: ResourceKind::VerifyMemory,
                message: e.to_string(),
            })
    })
    .map_err(|e| match e {
        MirVerifyError::Resource { .. } => {
            crate::MnError::Resource("verify-memory", format!("foreign.mir: {e:?}"))
        }
        _ => crate::MnError::Unsupported("foreign.authority", format!("foreign.mir: {e:?}")),
    })?;
    admit_declarations(unit, environment)
        .map_err(|e| crate::MnError::Unsupported("foreign.authority", e))
}

fn admit_declarations(
    unit: &ace_av_core::mir::MirModule,
    environment: &AdmittedForeign,
) -> Result<(), String> {
    for f in &unit.funcs {
        for block in &f.blocks {
            for instruction in &block.instrs {
                if let ace_av_core::mir::MirInstr::ForeignCall { declaration, .. } = instruction {
                    if !environment.admits_declaration(declaration) {
                        return Err("foreign.authority: native declaration differs from the current admitted binding".into());
                    }
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod aggregate_tests {
    use super::*;
    use ace_foreign_contract::resource::{
        CFieldType, CStructDef, ResKind, ResOut, ResourceForm, ResourceSig, RESOURCE_SIG_FORMAT,
    };

    #[test]
    fn sysv_parts_memory_and_win64_control() {
        use CFieldType::*;
        let record = |fields: Vec<CFieldType>| CStructDef {
            name: "Data".into(),
            fields: fields
                .into_iter()
                .enumerate()
                .map(|(i, t)| (format!("f{i}"), t))
                .collect(),
        };
        let mix = record(vec![F64, U64]);
        let mut sig = ResourceSig {
            format: RESOURCE_SIG_FORMAT.into(),
            params: vec![ResKind::RecVal(mix.clone())],
            form: ResourceForm::Pure {
                ret: ResOut::RecVal(mix),
            },
            atomic: false,
            noescape: true,
            typed_peer: false,
            wide_scalars: true,
            owned_bytes: false,
            repr_c: true,
            typed_handles: false,
            structured_error: None,
            general_callbacks: false,
            typed_slices: false,
            async_completion: false,
        };
        let win = resource_signature(&sig).unwrap();
        let i64p = AbiParam::new(types::I64);
        assert_eq!(win.params, [i64p, i64p]);
        assert_eq!(win.returns, [i64p]);
        let sysv = resource_signature_with(&sig, CallConv::SystemV).unwrap();
        assert_eq!(sysv.params, [AbiParam::new(types::F64), i64p]);
        assert_eq!(sysv.returns, sysv.params);
        // Six GP arguments including sret. The mixed argument cannot
        // consume XMM0 and must leave it available for the trailing double.
        let large = record(vec![U64; 3]);
        sig.form = ResourceForm::Pure {
            ret: ResOut::RecVal(large.clone()),
        };
        sig.params.splice(0..0, vec![ResKind::U64; 5]);
        sig.params.extend([ResKind::F64, ResKind::RecVal(large)]);
        let sysv = resource_signature_with(&sig, CallConv::SystemV).unwrap();
        let stack = |n| {
            AbiParam::special(
                types::I64,
                cranelift_codegen::ir::ArgumentPurpose::StructArgument(n),
            )
        };
        assert_eq!(sysv.params[..6], [i64p; 6]);
        assert_eq!(
            sysv.params[6..],
            [stack(16), AbiParam::new(types::F64), stack(24)]
        );
        assert_eq!(sysv.returns, [i64p]);
    }

    #[test]
    fn aapcs64_six_prototypes_hfa_spill_and_x8_sret() {
        use CFieldType::*;
        let record = |name: &str, fields: Vec<CFieldType>| CStructDef {
            name: name.into(),
            fields: fields
                .into_iter()
                .enumerate()
                .map(|(i, t)| (format!("f{i}"), t))
                .collect(),
        };
        let small3 = record("Small3", vec![U8, U8, U8]);
        let trio = record("Trio", vec![F32, F32, F32]);
        let pair = record("Pair", vec![F64, F64]);
        let quad = record("Quad", vec![Struct(pair.clone()), Struct(pair.clone())]);
        let mix = record("Mix", vec![F64, I64]);
        let large = record("Large", vec![U64, U64, U64]);
        let mk = |params: Vec<ResKind>, ret: CStructDef| ResourceSig {
            format: RESOURCE_SIG_FORMAT.into(),
            params,
            form: ResourceForm::Pure {
                ret: ResOut::RecVal(ret),
            },
            atomic: false,
            noescape: true,
            typed_peer: false,
            wide_scalars: true,
            owned_bytes: false,
            repr_c: true,
            typed_handles: false,
            structured_error: None,
            general_callbacks: false,
            typed_slices: false,
            async_completion: false,
        };
        let arm = |sig: &ResourceSig| {
            resource_signature_for_abi(sig, CallConv::SystemV, ProviderAbi::Aapcs64).unwrap()
        };
        let i64p = AbiParam::new(types::I64);
        let i32p = AbiParam::new(types::I32);
        let f32p = AbiParam::new(types::F32);
        let f64p = AbiParam::new(types::F64);
        let sret = AbiParam::special(
            types::I64,
            cranelift_codegen::ir::ArgumentPurpose::StructReturn,
        );

        let bump = arm(&mk(vec![ResKind::RecVal(small3.clone())], small3));
        assert_eq!(bump.params, [i64p]);
        assert_eq!(bump.returns, [i64p]);

        let rotate = arm(&mk(
            vec![ResKind::RecVal(trio.clone()), ResKind::F32],
            trio.clone(),
        ));
        assert_eq!(rotate.params, [f32p, f32p, f32p, f32p]);
        assert_eq!(rotate.returns, [f32p, f32p, f32p]);

        let swapq = arm(&mk(
            vec![ResKind::I32, ResKind::RecVal(quad.clone()), ResKind::F64],
            quad,
        ));
        assert_eq!(swapq.params, [i32p, f64p, f64p, f64p, f64p, f64p]);
        assert_eq!(swapq.returns, [f64p, f64p, f64p, f64p]);

        let mixed = arm(&mk(
            vec![ResKind::RecVal(mix.clone()), ResKind::I64, ResKind::F64],
            mix.clone(),
        ));
        assert_eq!(mixed.params, [i64p, i64p, i64p, f64p]);
        assert_eq!(mixed.returns, [i64p, i64p]);

        let big = arm(&mk(
            vec![ResKind::U64, ResKind::RecVal(large.clone()), ResKind::U64],
            large,
        ));
        assert_eq!(big.params, [sret, i64p, i64p, i64p]);
        assert!(big.returns.is_empty());

        // pressure: 7 f64 (d0..d6), pad d7 (1 f64), Trio on stack (2 f64 words), trailing h (f64 on stack).
        let mut p_params = vec![ResKind::F64; 7];
        p_params.extend([ResKind::RecVal(trio), ResKind::F64]);
        let pressure = arm(&mk(p_params, pair.clone()));
        assert_eq!(pressure.params, [f64p; 11]);
        assert_eq!(pressure.returns, [f64p, f64p]);

        // GP spill: 7 u64 (x0..x6), pad x7 (1 i64), Mix on stack (2 i64 words), trailing u64 (stack) + f64 (d0).
        let mut g_params = vec![ResKind::U64; 7];
        g_params.extend([ResKind::RecVal(mix), ResKind::U64, ResKind::F64]);
        let gp_spill = arm(&mk(g_params, pair));
        assert_eq!(gp_spill.params[..11], [i64p; 11]);
        assert_eq!(gp_spill.params[11], f64p);
        assert_eq!(gp_spill.returns, [f64p, f64p]);
    }
}
