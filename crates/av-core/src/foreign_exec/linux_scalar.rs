//! Fixed scalar prototypes only. No varargs, aggregate classification,
//! callback frames or borrowed resources. Both Linux ABIs allocate GP and
//! FP independently and spill in source order into eight-byte stack slots.
use super::{DynRetBank, DynRetBits};
use ace_foreign_contract::{
    plan::ProviderAbi,
    resource::{ResKind, ResOut, ResourceForm, ResourceSig},
};

// A 16-word signature can spill at most ten GP words on SysV or eight
// words on AAPCS64. All unused register and stack lanes are initialized.
#[repr(C)]
#[derive(Default)]
struct Frame {
    gp: [u64; 8],
    fp: [u64; 8],
    stack: [u64; 10],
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
        if sig.async_completion {
            return None;
        }
        let (result, out) = match &sig.form {
            ResourceForm::Pure { ret } => (ret, false),
            ResourceForm::Fallible {
                ctx: None,
                out: Some(ret),
            } => (ret, true),
            ResourceForm::Fallible {
                ctx: None,
                out: None,
            } => (&ResOut::I32, false),
            _ => return None,
        };
        if !matches!(
            result,
            ResOut::I32
                | ResOut::U32
                | ResOut::I64
                | ResOut::U64
                | ResOut::Bool
                | ResOut::Char
                | ResOut::F32
                | ResOut::F64
                | ResOut::Void
        ) {
            return None;
        }
        let mut frame = Self::default();
        let (mut gp, mut fp, mut spill) = (0, 0, 0);
        for (index, &bits) in words.iter().enumerate() {
            // The checked marshaler puts f32 in the low 32 bits, never
            // converting it to f64. Same low-lane rule on the stack.
            let float = match sig.params.get(index) {
                Some(ResKind::F32 | ResKind::F64) => true,
                Some(
                    ResKind::I32
                    | ResKind::U32
                    | ResKind::I64
                    | ResKind::U64
                    | ResKind::Bool
                    | ResKind::Char,
                ) => false,
                None if out && index == sig.params.len() => false,
                _ => return None,
            };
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
        debug_assert_eq!(words.len(), sig.params.len() + usize::from(out));
        Some(frame)
    }
}

/// # Safety
/// The live table owns the address of the admitted, non-unwinding C
/// function. The caller has checked every argument and the 16-word cap.
/// The frame and any trailing out cell live through this synchronous call
/// on the invoking thread. No pointers may be retained by the provider.
pub(super) unsafe fn invoke(
    addr: usize,
    sig: &ResourceSig,
    words: &[u64],
    ret: DynRetBank,
) -> Option<DynRetBits> {
    let frame = Frame::pack(ProviderAbi::current()?, sig, words)?;
    let gp: u64;
    let fp: f64;
    // SAFETY: repr(C) gives three contiguous word arrays at 0, 64, 128.
    // asm! enters with call-site alignment. Allocate a multiple of 16
    // and restore SP before leaving. clobber_abi includes the link
    // register and caller-saved SIMD registers. Only the declared result
    // lane is observed. No Rust function pointer with a guessed prototype.
    #[cfg(target_arch = "aarch64")]
    unsafe {
        core::arch::asm!(
            "sub sp, sp, #64",
            "ldp q0, q1, [x9, #128]",
            "ldp q2, q3, [x9, #160]",
            "stp q0, q1, [sp]",
            "stp q2, q3, [sp, #32]",
            "ldp x0, x1, [x9]",
            "ldp x2, x3, [x9, #16]",
            "ldp x4, x5, [x9, #32]",
            "ldp x6, x7, [x9, #48]",
            "ldp d0, d1, [x9, #64]",
            "ldp d2, d3, [x9, #80]",
            "ldp d4, d5, [x9, #96]",
            "ldp d6, d7, [x9, #112]",
            "blr x10",
            "add sp, sp, #64",
            in("x9") &frame, in("x10") addr,
            lateout("x0") gp, lateout("v0") fp, clobber_abi("C"),
        );
    }
    #[cfg(target_arch = "x86_64")]
    unsafe {
        core::arch::asm!(
            "sub rsp, 80",
            "lea rsi, [r10 + 128]",
            "mov rdi, rsp",
            "mov ecx, 10",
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
            "add rsp, 80",
            in("r10") &frame, in("r11") addr,
            lateout("rax") gp, lateout("xmm0") fp, clobber_abi("C"),
        );
    }
    Some(match ret {
        DynRetBank::Gp => DynRetBits::Gp(gp),
        DynRetBank::F32 => DynRetBits::F32(fp.to_bits() as u32),
        DynRetBank::F64 => DynRetBits::F64(fp.to_bits()),
        DynRetBank::Void => DynRetBits::Void,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn independent_banks_and_spill_order() {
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
                assert_eq!(frame.stack, [7, 9, 10, 12, 13, 14, 15, 16, 0, 0]);
            } else {
                assert_eq!(frame.gp, [1, 2, 3, 4, 5, 6, 7, 9]);
                assert_eq!(frame.stack, [10, 12, 13, 14, 15, 16, 0, 0, 0, 0]);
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
