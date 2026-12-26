//! Fixed GNU Linux calls. Scalar and aggregate paths share the physical
//! transfer. Classification and bounds checks happen before the call.
use super::{AlignedBuf, DynRetBank, DynRetBits};
use ace_foreign_contract::aggregate::{Lane, LinuxCall, Pass};
use ace_foreign_contract::{
    plan::ProviderAbi,
    resource::{ResKind, ResOut, ResourceForm, ResourceSig},
};

// MEMORY arguments may put all 16 admitted words on the stack.
#[repr(C)]
#[derive(Default)]
struct Frame {
    gp: [u64; 8],
    fp: [u64; 8],
    stack: [u64; 16],
    indirect: u64,
}

impl Frame {
    /// Called after lookup (including is_dynamic_admissible) and exact
    /// argument-kind checking. The optional trailing out pointer is GP.
    fn pack(abi: ProviderAbi, sig: &ResourceSig, words: &[u64]) -> Option<Self> {
        let capacity = match abi {
            ProviderAbi::SysV => 6,
            ProviderAbi::Aapcs64 => 8,
            ProviderAbi::Win64 => return None,
        };
        if !sig.is_sync_scalar()
            && !sig.is_linux_callback_or_async()
            && !(abi == ProviderAbi::Aapcs64 && sig.is_aapcs64_sync_bulk_or_resource())
        {
            return None;
        }
        // A callback or view/slice may expand into two GP arguments. Classify
        // the flattened words, not the logical parameter at the same index.
        let mut floating = [false; 16];
        let mut explicit = 0;
        for p in &sig.params {
            floating[explicit] = matches!(p, ResKind::F32 | ResKind::F64);
            explicit += p.phys_args();
        }
        let trailing = if sig.async_completion {
            3 // done, context, cancellation byte
        } else {
            usize::from(matches!(
                sig.form,
                ResourceForm::Fallible { out: Some(_), .. }
                    | ResourceForm::Pure {
                        ret: ResOut::OwnedStr | ResOut::OwnedBytes
                    }
            ))
        };
        debug_assert_eq!(words.len(), explicit + trailing);
        let mut frame = Self::default();
        let (mut gp, mut fp, mut spill) = (0, 0, 0);
        for (index, &bits) in words.iter().enumerate() {
            // The checked marshaler puts f32 in the low 32 bits, never
            // converting it to f64. Same low-lane rule on the stack.
            let float = floating[index];
            if float && fp < 8 {
                frame.fp[fp] = bits;
                fp += 1;
            } else if !float && gp < capacity {
                frame.gp[gp] = bits;
                gp += 1;
            } else {
                frame.stack[spill] = bits;
                spill += 1;
            }
        }
        Some(frame)
    }
}

/// # Safety
/// The live table owns the address of the admitted, non-unwinding C
/// function. The caller has checked every argument and the 16-word cap.
/// The frame and any trailing out cell live through this synchronous call
/// on the invoking thread. Only storable leases and accepted async
/// registrations may escape, under their respective lifetime protocols.
pub(super) unsafe fn invoke(
    addr: usize,
    sig: &ResourceSig,
    words: &[u64],
    ret: DynRetBank,
) -> Option<DynRetBits> {
    let frame = Frame::pack(ProviderAbi::current()?, sig, words)?;
    Some(unsafe { transfer(addr, &frame) }.scalar(ret))
}

struct Returned {
    gp: [u64; 2],
    fp: [u64; 4],
}

impl Returned {
    fn scalar(&self, bank: DynRetBank) -> DynRetBits {
        match bank {
            DynRetBank::Gp => DynRetBits::Gp(self.gp[0]),
            DynRetBank::F32 => DynRetBits::F32(self.fp[0] as u32),
            DynRetBank::F64 => DynRetBits::F64(self.fp[0]),
            DynRetBank::Void => DynRetBits::Void,
        }
    }

    fn store(&self, lanes: &[Lane], mut dst: &mut [u8]) {
        let mut gp = self.gp.iter();
        let mut fp = self.fp.iter();
        for &lane in lanes {
            let bits = if lane == Lane::Gp {
                gp.next()
            } else {
                fp.next()
            }
            .unwrap();
            let width = dst.len().min(if lane == Lane::Single { 4 } else { 8 });
            dst[..width].copy_from_slice(&bits.to_le_bytes()[..width]);
            dst = &mut dst[width..];
        }
        debug_assert!(dst.is_empty());
    }
}

fn take(bytes: &mut &[u8], width: usize) -> u64 {
    let mut bits = [0; 8];
    let n = width.min(bytes.len());
    bits[..n].copy_from_slice(&bytes[..n]);
    *bytes = &bytes[n..];
    u64::from_le_bytes(bits)
}

/// # Safety
/// Same contract as invoke. The validated plan matches sig, words holds
/// indices into live aligned copies for RecVal, and output owns the entire
/// pure result. Fallible outputs are already explicit trailing pointers.
pub(super) unsafe fn invoke_aggregate(
    addr: usize,
    sig: &ResourceSig,
    plan: &LinuxCall,
    words: &[u64],
    records: &mut [AlignedBuf],
    mut output: Option<&mut AlignedBuf>,
    ret: DynRetBank,
) -> DynRetBits {
    let frame = pack_aggregate(
        ProviderAbi::current().unwrap(),
        sig,
        plan,
        words,
        records,
        output.as_deref_mut(),
    );
    let returned = unsafe { transfer(addr, &frame) };
    if let Some(Pass::Registers(lanes)) = &plan.result {
        returned.store(lanes, output.unwrap().as_mut_slice());
    }
    returned.scalar(ret)
}

fn pack_aggregate(
    abi: ProviderAbi,
    sig: &ResourceSig,
    plan: &LinuxCall,
    words: &[u64],
    records: &mut [AlignedBuf],
    output: Option<&mut AlignedBuf>,
) -> Frame {
    let mut frame = Frame::default();
    let mut gp = frame.gp.iter_mut();
    let mut fp = frame.fp.iter_mut();
    let mut stack = frame.stack.iter_mut();
    if plan.result == Some(Pass::Indirect) {
        let address = output.unwrap().as_mut_ptr() as u64;
        if abi == ProviderAbi::Aapcs64 {
            frame.indirect = address;
        } else {
            *gp.next().unwrap() = address;
        }
    }
    assert_eq!(plan.args.len(), words.len());
    for (i, (arg, &word)) in plan.args.iter().zip(words).enumerate() {
        let bits;
        let mut bytes: &[u8] = if matches!(sig.params.get(i), Some(ResKind::RecVal(_))) {
            let record = &mut records[word as usize];
            if arg.reference {
                bits = (record.as_mut_ptr() as u64).to_le_bytes();
                &bits
            } else {
                record.as_slice()
            }
        } else {
            bits = word.to_le_bytes();
            &bits
        };
        match &arg.place {
            Pass::Stack(n) => {
                for _ in 0..*n {
                    *stack.next().unwrap() = take(&mut bytes, 8);
                }
            }
            Pass::Registers(lanes) => {
                for &lane in lanes {
                    let dst = if lane == Lane::Gp {
                        gp.next()
                    } else {
                        fp.next()
                    };
                    *dst.unwrap() = take(&mut bytes, if lane == Lane::Single { 4 } else { 8 });
                }
            }
            Pass::Indirect => unreachable!("copy address has a GP or stack placement"),
        }
        debug_assert!(bytes.is_empty());
    }
    frame
}

// These offsets are part of the inline assembly contract.
const _: () = {
    assert!(std::mem::offset_of!(Frame, fp) == 64);
    assert!(std::mem::offset_of!(Frame, stack) == 128);
    assert!(std::mem::offset_of!(Frame, indirect) == 256);
};

unsafe fn transfer(addr: usize, frame: &Frame) -> Returned {
    let (g0, g1): (u64, u64);
    let (f0, f1): (f64, f64);
    #[cfg(target_arch = "aarch64")]
    let (f2, f3): (f64, f64);
    #[cfg(target_arch = "x86_64")]
    let (f2, f3) = (0f64, 0f64);
    // SAFETY: repr(C) gives three contiguous word arrays at 0, 64, 128.
    // asm! enters with call-site alignment. Allocate a multiple of 16
    // and restore SP before leaving. clobber_abi includes the link
    // register and caller-saved SIMD registers. Only the declared result
    // lane is observed. No Rust function pointer with a guessed prototype.
    #[cfg(target_arch = "aarch64")]
    unsafe {
        core::arch::asm!(
            "sub sp, sp, #128",
            "ldp q0, q1, [x9, #128]",
            "ldp q2, q3, [x9, #160]",
            "stp q0, q1, [sp]",
            "stp q2, q3, [sp, #32]",
            "ldp q0, q1, [x9, #192]",
            "ldp q2, q3, [x9, #224]",
            "stp q0, q1, [sp, #64]",
            "stp q2, q3, [sp, #96]",
            "ldr x8, [x9, #256]",
            "ldp x0, x1, [x9]",
            "ldp x2, x3, [x9, #16]",
            "ldp x4, x5, [x9, #32]",
            "ldp x6, x7, [x9, #48]",
            "ldp d0, d1, [x9, #64]",
            "ldp d2, d3, [x9, #80]",
            "ldp d4, d5, [x9, #96]",
            "ldp d6, d7, [x9, #112]",
            "blr x10",
            "add sp, sp, #128",
            in("x9") frame, in("x10") addr,
            lateout("x0") g0, lateout("x1") g1,
            lateout("v0") f0, lateout("v1") f1, lateout("v2") f2, lateout("v3") f3, clobber_abi("C"),
        );
    }
    #[cfg(target_arch = "x86_64")]
    unsafe {
        core::arch::asm!(
            "sub rsp, 128",
            "lea rsi, [r10 + 128]",
            "mov rdi, rsp",
            "mov ecx, 16",
            "rep movsq",
            "mov rdi, [r10]",
            "mov rsi, [r10 + 8]",
            "mov rdx, [r10 + 16]",
            "mov rcx, [r10 + 24]",
            "mov r8, [r10 + 32]",
            "mov r9, [r10 + 40]",
            "movq xmm0, [r10 + 64]",
            "movq xmm1, [r10 + 72]",
            "movq xmm2, [r10 + 80]",
            "movq xmm3, [r10 + 88]",
            "movq xmm4, [r10 + 96]",
            "movq xmm5, [r10 + 104]",
            "movq xmm6, [r10 + 112]",
            "movq xmm7, [r10 + 120]",
            "call r11",
            "add rsp, 128",
            in("r10") frame, in("r11") addr,
            lateout("rax") g0, lateout("rdx") g1,
            lateout("xmm0") f0, lateout("xmm1") f1, clobber_abi("C"),
        );
    }
    Returned {
        gp: [g0, g1],
        fp: [f0.to_bits(), f1.to_bits(), f2.to_bits(), f3.to_bits()],
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sysv_record_registers_stack_and_result() {
        use ace_foreign_contract::resource::{CFieldType::*, CStructDef, ResOut};
        let mix = CStructDef {
            name: "Mix".into(),
            fields: vec![("x".into(), F64), ("n".into(), U64)],
        };
        let big = CStructDef {
            name: "Big".into(),
            fields: vec![(
                "values".into(),
                Array {
                    elem: Box::new(U64),
                    len: 3,
                },
            )],
        };
        let mut sig = ResourceSig {
            format: ace_foreign_contract::resource::RESOURCE_SIG_FORMAT.into(),
            params: vec![
                ResKind::RecVal(mix.clone()),
                ResKind::RecVal(big.clone()),
                ResKind::U64,
            ],
            form: ResourceForm::Pure {
                ret: ResOut::RecVal(big),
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
        let plan = LinuxCall::plan(ProviderAbi::SysV, &sig).unwrap().unwrap();
        let mut records = [
            AlignedBuf::new(16, 8).unwrap(),
            AlignedBuf::new(24, 8).unwrap(),
        ];
        for (i, bytes) in records
            .iter_mut()
            .flat_map(|r| r.as_mut_slice().chunks_mut(8))
            .enumerate()
        {
            bytes.copy_from_slice(&(i as u64 + 10).to_le_bytes());
        }
        let mut dst = AlignedBuf::new(24, 8).unwrap();
        let frame = pack_aggregate(
            ProviderAbi::SysV,
            &sig,
            &plan,
            &[0, 1, 99],
            &mut records,
            Some(&mut dst),
        );
        assert_eq!(frame.gp[..3], [dst.as_ptr() as u64, 11, 99]);
        assert_eq!(frame.fp[0], 10);
        assert_eq!(frame.stack[..3], [12, 13, 14]);
        sig.form = ResourceForm::Pure {
            ret: ResOut::RecVal(mix),
        };
        let plan = LinuxCall::plan(ProviderAbi::SysV, &sig).unwrap().unwrap();
        let Some(Pass::Registers(lanes)) = plan.result else {
            panic!()
        };
        let ret = Returned {
            gp: [100, 101],
            fp: [200, 201, 202, 203],
        };
        ret.store(&lanes, &mut dst.as_mut_slice()[..16]);
        assert_eq!(&dst.as_slice()[..8], &200u64.to_le_bytes());
        assert_eq!(&dst.as_slice()[8..16], &100u64.to_le_bytes());
    }

    #[test]
    fn independent_banks_and_spill_order() {
        use ace_foreign_contract::resource::ResOut;
        use ResKind::{F32, F64, U64};
        let mut sig = ResourceSig {
            format: ace_foreign_contract::resource::RESOURCE_SIG_FORMAT.into(),
            params: vec![
                U64, U64, U64, U64, U64, U64, U64, F64, U64, U64, F32, U64, U64, U64, U64, U64,
            ],
            form: ResourceForm::Pure { ret: ResOut::U64 },
            atomic: false,
            noescape: true,
            typed_peer: false,
            wide_scalars: true,
            owned_bytes: false,
            repr_c: false,
            typed_handles: false,
            structured_error: None,
            general_callbacks: false,
            typed_slices: false,
            async_completion: false,
        };
        let words: Vec<_> = (1..=16).collect();
        assert!(super::super::is_dynamic_admissible(&sig));
        for abi in [ProviderAbi::SysV, ProviderAbi::Aapcs64] {
            let frame = Frame::pack(abi, &sig, &words).unwrap();
            assert_eq!(frame.fp, [8, 11, 0, 0, 0, 0, 0, 0]);
            if abi == ProviderAbi::SysV {
                assert_eq!(frame.gp, [1, 2, 3, 4, 5, 6, 0, 0]);
                assert_eq!(frame.stack[..10], [7, 9, 10, 12, 13, 14, 15, 16, 0, 0]);
            } else {
                assert_eq!(frame.gp, [1, 2, 3, 4, 5, 6, 7, 9]);
                assert_eq!(frame.stack[..10], [10, 12, 13, 14, 15, 16, 0, 0, 0, 0]);
            }
        }
        sig.params = vec![F64, F64, F64, F64, F64, F64, F64, F64, F32, U64, F64];
        for abi in [ProviderAbi::SysV, ProviderAbi::Aapcs64] {
            let frame = Frame::pack(abi, &sig, &words[..11]).unwrap();
            assert_eq!(frame.fp, [1, 2, 3, 4, 5, 6, 7, 8]);
            assert_eq!(frame.gp[0], 10);
            assert_eq!(frame.stack[..2], [9, 11]);
        }
        sig.params[0] = ResKind::ViewText;
        assert!(Frame::pack(ProviderAbi::SysV, &sig, &words[..12]).is_none());
    }
}
