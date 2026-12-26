//! Physical layout for synchronous repr(C) calls. The legacy serialized
//! Windows profile stays unchanged. Never infer a target from the host here.
use crate::{
    plan::ProviderAbi,
    resource::{
        win64_is_register_sized, CFieldType, CStructDef, ResKind, ResOut, ResourceForm, ResourceSig,
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lane {
    Gp,
    /// One eightbyte (including a pair of packed floats on SysV).
    Fp,
    /// One AAPCS64 single-precision HFA element.
    Single,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Pass {
    Registers(Vec<Lane>),
    /// Eight-byte words, including tail padding.
    Stack(usize),
    /// Address of a caller-owned copy (argument) or result buffer.
    Indirect,
}

fn visit(
    def: &CStructDef,
    base: u32,
    leaf: &mut impl FnMut(u32, &CFieldType),
) -> Result<(), String> {
    fn field(
        ty: &CFieldType,
        off: u32,
        leaf: &mut impl FnMut(u32, &CFieldType),
    ) -> Result<(), String> {
        match ty {
            CFieldType::Struct(s) => visit(s, off, leaf)?,
            CFieldType::Array { elem, len } => {
                let size = elem.size_align()?.0;
                for i in 0..*len {
                    field(elem, off + i * size, leaf)?;
                }
            }
            _ => leaf(off, ty),
        }
        Ok(())
    }
    for ((_, ty), offset) in def.fields.iter().zip(def.layout()?.field_offsets) {
        field(ty, base + offset, leaf)?;
    }
    Ok(())
}

/// Direct register classes before argument register pressure. SysV MEMORY
/// results use an implicit first argument, not a stack return value.
pub fn classify(abi: ProviderAbi, def: &CStructDef, result: bool) -> Result<Pass, String> {
    use Lane::*;
    def.validate()?;
    let size = def.layout()?.size as usize;
    let words = size.div_ceil(8);
    Ok(match abi {
        ProviderAbi::Win64 if win64_is_register_sized(size as u32) => Pass::Registers(vec![Gp]),
        ProviderAbi::Win64 => Pass::Indirect,
        ProviderAbi::SysV if size > 16 && !result => Pass::Stack(words),
        ProviderAbi::SysV if size > 16 => Pass::Indirect,
        ProviderAbi::SysV => {
            // All leaves in the supported natural layout have alignment <=8
            // and fit one eightbyte. INTEGER dominates SSE within that word.
            let mut lanes = vec![Fp; words];
            visit(def, 0, &mut |off, ty| {
                if !matches!(ty, CFieldType::F32 | CFieldType::F64) {
                    lanes[off as usize / 8] = Gp;
                }
            })?;
            Pass::Registers(lanes)
        }
        ProviderAbi::Aapcs64 if size > 32 => Pass::Indirect,
        ProviderAbi::Aapcs64 => {
            let mut leaves = Vec::new();
            visit(def, 0, &mut |_, ty| {
                leaves.push(match ty {
                    CFieldType::F32 => Single,
                    CFieldType::F64 => Fp,
                    _ => Gp,
                })
            })?;
            if leaves.len() <= 4 && leaves[0] != Gp && leaves.iter().all(|x| *x == leaves[0]) {
                Pass::Registers(leaves)
            } else if size <= 16 {
                Pass::Registers(vec![Gp; words])
            } else {
                Pass::Indirect
            }
        }
    })
}

#[derive(Debug)]
pub struct Argument {
    /// Pass a pointer to the private by-value copy (AAPCS64 B.4).
    pub reference: bool,
    pub place: Pass,
}

#[derive(Debug)]
pub struct LinuxCall {
    /// One per source parameter plus any explicit trailing out pointer.
    pub args: Vec<Argument>,
    /// Only pure record returns need special capture.
    pub result: Option<Pass>,
}

impl ResourceSig {
    pub fn has_by_value_record(&self) -> bool {
        self.params.iter().any(|p| matches!(p, ResKind::RecVal(_)))
            || matches!(
                &self.form,
                ResourceForm::Pure {
                    ret: ResOut::RecVal(_)
                }
            )
    }
}

impl LinuxCall {
    /// Scalar-only and Win64 signatures retain their existing paths.
    /// A rejected aggregate must never fall through to those paths.
    pub fn plan(abi: ProviderAbi, sig: &ResourceSig) -> Result<Option<Self>, String> {
        use Lane::*;
        if abi == ProviderAbi::Win64 || !sig.has_by_value_record() {
            return Ok(None);
        }
        sig.validate()?;
        let unsupported = "foreign.abi: unsupported Linux by-value signature";
        if sig.async_completion || sig.contains_cstr() || sig.requires_unsafe_raw_ptr() {
            return Err(unsupported.into());
        }
        let (ret, out) = match &sig.form {
            ResourceForm::Pure { ret } => (Some(ret), false),
            ResourceForm::Fallible { ctx: None, out } => (out.as_ref(), out.is_some()),
            _ => return Err(unsupported.into()),
        };
        let result = match ret {
            Some(ResOut::RecVal(def)) if !out => Some(classify(abi, def, true)?),
            Some(
                ResOut::OwnedBytes
                | ResOut::OwnedStr
                | ResOut::Handle { .. }
                | ResOut::TypedHandle(_),
            ) => return Err(unsupported.into()),
            _ => None,
        };
        let arm = abi == ProviderAbi::Aapcs64;
        // AAPCS64 x8 does not consume x0. SysV sret consumes rdi.
        let mut gp = usize::from(!arm && result == Some(Pass::Indirect));
        let mut fp = 0;
        let mut slots = gp;
        let limit = if arm { 8 } else { 6 };
        let mut args = Vec::new();
        let trailing = out.then_some(ResKind::I32);
        for param in sig.params.iter().chain(trailing.iter()) {
            let (class, words) = match param {
                ResKind::RecVal(def) => (
                    classify(abi, def, false)?,
                    (def.layout()?.size as usize).div_ceil(8),
                ),
                ResKind::F32 | ResKind::F64 => (Pass::Registers(vec![Fp]), 1),
                ResKind::I32
                | ResKind::U32
                | ResKind::I64
                | ResKind::U64
                | ResKind::Bool
                | ResKind::Char
                | ResKind::CEnum(_)
                | ResKind::RecPtr { .. }
                | ResKind::TypedHandle { .. } => (Pass::Registers(vec![Gp]), 1),
                _ => return Err(unsupported.into()),
            };
            let reference = class == Pass::Indirect;
            let (class, words) = if reference {
                (Pass::Registers(vec![Gp]), 1)
            } else {
                (class, words)
            };
            let place = match class {
                Pass::Registers(lanes) => {
                    let ng = lanes.iter().filter(|l| **l == Gp).count();
                    let nf = lanes.len() - ng;
                    if gp + ng <= limit && fp + nf <= 8 {
                        gp += ng;
                        fp += nf;
                        Pass::Registers(lanes)
                    } else {
                        // SysV rolls back the entire argument. ARM exhausts
                        // its single applicable bank, including on HFA spill.
                        if arm {
                            if ng != 0 {
                                gp = limit;
                            } else {
                                fp = 8;
                            }
                        }
                        Pass::Stack(words)
                    }
                }
                other => other,
            };
            slots += match &place {
                Pass::Registers(lanes) => lanes.len(),
                Pass::Stack(n) => *n,
                Pass::Indirect => unreachable!(),
            };
            if slots > 16 {
                return Err("foreign.abi: Linux aggregate exceeds 16 physical slots".into());
            }
            args.push(Argument { reference, place });
        }
        Ok(Some(Self { args, result }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use CFieldType::*;
    use Lane::*;
    use ProviderAbi::*;

    fn record(fields: Vec<CFieldType>) -> CStructDef {
        CStructDef {
            name: "Test".into(),
            fields: fields
                .into_iter()
                .enumerate()
                .map(|(i, t)| (format!("x{i}"), t))
                .collect(),
        }
    }

    #[test]
    fn nested_classes_and_boundaries() {
        let pair = record(vec![F64, F64]);
        let nested = record(vec![Array {
            elem: Box::new(Struct(pair)),
            len: 2,
        }]);
        assert_eq!(
            classify(Aapcs64, &nested, true).unwrap(),
            Pass::Registers(vec![Fp; 4])
        );
        assert_eq!(classify(SysV, &nested, true).unwrap(), Pass::Indirect);
        assert_eq!(classify(SysV, &nested, false).unwrap(), Pass::Stack(4));
        let small = record(vec![U8; 3]);
        assert_eq!(classify(Win64, &small, true).unwrap(), Pass::Indirect);
        for abi in [Aapcs64, SysV] {
            assert_eq!(
                classify(abi, &small, false).unwrap(),
                Pass::Registers(vec![Gp])
            );
            assert!(classify(abi, &record(vec![]), true).is_err());
        }
        for (fields, lanes) in [
            (vec![F32, F32, F64], vec![Fp, Fp]),
            (vec![F32, U32, F64], vec![Gp, Fp]),
            (vec![F64, U8], vec![Fp, Gp]),
        ] {
            let d = record(fields);
            assert_eq!(classify(SysV, &d, true).unwrap(), Pass::Registers(lanes));
            assert_eq!(
                classify(Aapcs64, &d, true).unwrap(),
                Pass::Registers(vec![Gp, Gp])
            );
        }
        assert_eq!(
            classify(Aapcs64, &record(vec![F32; 5]), true).unwrap(),
            Pass::Indirect
        );
        assert_eq!(
            classify(Win64, &record(vec![F64]), true).unwrap(),
            Pass::Registers(vec![Gp])
        );
    }

    #[test]
    fn rollback_exhaustion_and_budget() {
        let mut sig = ResourceSig {
            format: crate::resource::RESOURCE_SIG_FORMAT.into(),
            params: vec![ResKind::U64; 5],
            form: ResourceForm::Pure { ret: ResOut::U64 },
            noescape: true,
            repr_c: true,
            wide_scalars: true,
            atomic: false,
            typed_peer: false,
            owned_bytes: false,
            typed_handles: false,
            structured_error: None,
            general_callbacks: false,
            typed_slices: false,
            async_completion: false,
        };
        let plan = |abi, sig: &ResourceSig| LinuxCall::plan(abi, sig).unwrap().unwrap();
        sig.params
            .extend([ResKind::RecVal(record(vec![U64; 2])), ResKind::U64]);
        let args = plan(SysV, &sig).args;
        assert_eq!(args[5].place, Pass::Stack(2));
        assert_eq!(args[6].place, Pass::Registers(vec![Gp]));
        sig.params = vec![ResKind::F64; 7];
        sig.params
            .extend([ResKind::RecVal(record(vec![F32; 3])), ResKind::F32]);
        let args = plan(Aapcs64, &sig).args;
        assert_eq!(args[7].place, Pass::Stack(2));
        assert_eq!(args[8].place, Pass::Stack(1));
        assert_eq!(plan(SysV, &sig).args[8].place, Pass::Registers(vec![Fp]));
        sig.params = vec![ResKind::RecVal(record(vec![U64; 2])); 8];
        for abi in [SysV, Aapcs64] {
            assert_eq!(plan(abi, &sig).args.len(), 8);
            sig.params.push(ResKind::I32);
            assert!(LinuxCall::plan(abi, &sig)
                .unwrap_err()
                .contains("16 physical"));
            sig.params.pop();
        }
        sig.params.push(ResKind::ViewText);
        assert!(LinuxCall::plan(SysV, &sig)
            .unwrap_err()
            .contains("unsupported Linux"));
    }

    #[test]
    fn aapcs64_six_prototypes_and_gp_exhaustion() {
        let small3 = record(vec![U8, U8, U8]);
        let trio = record(vec![F32, F32, F32]);
        let pair = record(vec![F64, F64]);
        let quad = record(vec![Struct(pair.clone()), Struct(pair.clone())]);
        let mix = record(vec![F64, I64]);
        let large = record(vec![U64, U64, U64]);
        let mk = |params: Vec<ResKind>, ret: CStructDef| ResourceSig {
            format: crate::resource::RESOURCE_SIG_FORMAT.into(),
            params,
            form: ResourceForm::Pure {
                ret: ResOut::RecVal(ret),
            },
            noescape: true,
            repr_c: true,
            wide_scalars: true,
            atomic: false,
            typed_peer: false,
            owned_bytes: false,
            typed_handles: false,
            structured_error: None,
            general_callbacks: false,
            typed_slices: false,
            async_completion: false,
        };

        let bump = LinuxCall::plan(Aapcs64, &mk(vec![ResKind::RecVal(small3.clone())], small3))
            .unwrap()
            .unwrap();
        assert!(!bump.args[0].reference);
        assert_eq!(bump.args[0].place, Pass::Registers(vec![Gp]));
        assert_eq!(bump.result, Some(Pass::Registers(vec![Gp])));

        let rotate = LinuxCall::plan(
            Aapcs64,
            &mk(
                vec![ResKind::RecVal(trio.clone()), ResKind::F32],
                trio.clone(),
            ),
        )
        .unwrap()
        .unwrap();
        assert!(!rotate.args[0].reference);
        assert_eq!(rotate.args[0].place, Pass::Registers(vec![Single; 3]));
        assert_eq!(rotate.args[1].place, Pass::Registers(vec![Fp]));
        assert_eq!(rotate.result, Some(Pass::Registers(vec![Single; 3])));

        let swapq = LinuxCall::plan(
            Aapcs64,
            &mk(
                vec![ResKind::I32, ResKind::RecVal(quad.clone()), ResKind::F64],
                quad,
            ),
        )
        .unwrap()
        .unwrap();
        assert_eq!(swapq.args[0].place, Pass::Registers(vec![Gp]));
        assert_eq!(swapq.args[1].place, Pass::Registers(vec![Fp; 4]));
        assert_eq!(swapq.args[2].place, Pass::Registers(vec![Fp]));
        assert_eq!(swapq.result, Some(Pass::Registers(vec![Fp; 4])));

        let mixed = LinuxCall::plan(
            Aapcs64,
            &mk(
                vec![ResKind::RecVal(mix.clone()), ResKind::I64, ResKind::F64],
                mix.clone(),
            ),
        )
        .unwrap()
        .unwrap();
        assert_eq!(mixed.args[0].place, Pass::Registers(vec![Gp, Gp]));
        assert_eq!(mixed.args[1].place, Pass::Registers(vec![Gp]));
        assert_eq!(mixed.args[2].place, Pass::Registers(vec![Fp]));
        assert_eq!(mixed.result, Some(Pass::Registers(vec![Gp, Gp])));

        let big = LinuxCall::plan(
            Aapcs64,
            &mk(
                vec![ResKind::U64, ResKind::RecVal(large.clone()), ResKind::U64],
                large,
            ),
        )
        .unwrap()
        .unwrap();
        assert_eq!(big.result, Some(Pass::Indirect));
        assert!(!big.args[0].reference);
        assert_eq!(big.args[0].place, Pass::Registers(vec![Gp]));
        assert!(big.args[1].reference);
        assert_eq!(big.args[1].place, Pass::Registers(vec![Gp]));
        assert_eq!(big.args[2].place, Pass::Registers(vec![Gp]));

        let mut pressure_params = vec![ResKind::F64; 7];
        pressure_params.extend([ResKind::RecVal(trio), ResKind::F64]);
        let pressure = LinuxCall::plan(Aapcs64, &mk(pressure_params, pair.clone()))
            .unwrap()
            .unwrap();
        assert_eq!(pressure.args[7].place, Pass::Stack(2));
        assert_eq!(pressure.args[8].place, Pass::Stack(1));
        assert_eq!(pressure.result, Some(Pass::Registers(vec![Fp, Fp])));

        // GP bank exhaustion: 7 u64 + 16-byte Mix spills Mix and exhausts x7,
        // so trailing u64 also spills while a trailing f64 still uses d0.
        let mut gp_params = vec![ResKind::U64; 7];
        gp_params.extend([ResKind::RecVal(mix), ResKind::U64, ResKind::F64]);
        let gp_spill = LinuxCall::plan(Aapcs64, &mk(gp_params, pair))
            .unwrap()
            .unwrap();
        assert_eq!(gp_spill.args[7].place, Pass::Stack(2));
        assert_eq!(gp_spill.args[8].place, Pass::Stack(1));
        assert_eq!(gp_spill.args[9].place, Pass::Registers(vec![Fp]));
    }
}
