//! Linux GNU callback entry. The two register files are allocated independently.
//! With <=12 physical words at most one file can spill (6+8 or 8+8 registers),
//! so its excess words start at the first incoming stack argument.
use super::{ace_av_cb_tramp_dispatch, CallbackSig, CallbackVal};

#[repr(C)]
pub struct RawArgs {
    gp: [u64; 8],
    fp: [u64; 8],
    stack: *const u64,
}

// A trampoline must locate userdata before it has the lease or signature.
// Encode the GP ordinal, including both words of each preceding view.
pub(super) fn userdata_slot(sig: &CallbackSig) -> Option<usize> {
    let pos = sig.userdata_pos?;
    Some(
        sig.params[..pos]
            .iter()
            .filter(|v| !matches!(v, CallbackVal::F32 | CallbackVal::F64))
            .map(CallbackVal::phys_slots)
            .sum(),
    )
}

pub(super) unsafe fn read_slot(args: &RawArgs, phys: usize, fp_before: usize, float: bool) -> u64 {
    let (regs, index) = if float {
        (&args.fp[..], fp_before)
    } else {
        let n = if cfg!(target_arch = "x86_64") { 6 } else { 8 };
        (&args.gp[..n], phys - fp_before)
    };
    if index < regs.len() {
        regs[index]
    } else {
        unsafe { *args.stack.add(index - regs.len()) }
    }
}

// Offsets 0/64/128 are RawArgs, 136/144 are the two return lanes.
// Entry stubs only touch a caller-saved scratch register.
#[cfg(target_arch = "aarch64")]
core::arch::global_asm!(
    r#"
    .text
    .p2align 2
    .Lace_cb_common:
        sub sp, sp, #176
        stp x29, x30, [sp, #160]
        add x29, sp, #160
        stp x0, x1, [sp]
        stp x2, x3, [sp, #16]
        stp x4, x5, [sp, #32]
        stp x6, x7, [sp, #48]
        stp d0, d1, [sp, #64]
        stp d2, d3, [sp, #80]
        stp d4, d5, [sp, #96]
        stp d6, d7, [sp, #112]
        add x1, sp, #176
        str x1, [sp, #128]
        mov w0, w9
        mov x1, sp
        add x2, sp, #136
        bl {dispatch}
        ldr x0, [sp, #136]
        ldr d0, [sp, #144]
        ldp x29, x30, [sp, #160]
        add sp, sp, #176
        ret
    .macro ace_stub name, id
        .globl \name
        .hidden \name
        .type \name,%function
    \name:
        bti c
        mov w9, #\id
        b .Lace_cb_common
    .endm
    "#,
    include_str!("stubs.inc"),
    dispatch = sym ace_av_cb_tramp_dispatch,
);

#[cfg(target_arch = "x86_64")]
core::arch::global_asm!(
    r#"
    .text
    .Lace_cb_common:
        sub rsp, 168
        mov [rsp], rdi
        mov [rsp+8], rsi
        mov [rsp+16], rdx
        mov [rsp+24], rcx
        mov [rsp+32], r8
        mov [rsp+40], r9
        xor eax, eax
        mov [rsp+48], rax
        mov [rsp+56], rax
        movq [rsp+64], xmm0
        movq [rsp+72], xmm1
        movq [rsp+80], xmm2
        movq [rsp+88], xmm3
        movq [rsp+96], xmm4
        movq [rsp+104], xmm5
        movq [rsp+112], xmm6
        movq [rsp+120], xmm7
        lea rax, [rsp+176]
        mov [rsp+128], rax
        mov edi, r10d
        mov rsi, rsp
        lea rdx, [rsp+136]
        call {dispatch}
        mov rax, [rsp+136]
        movq xmm0, [rsp+144]
        add rsp, 168
        ret
    .macro ace_stub name, id
        .globl \name
        .hidden \name
        .type \name,@function
    \name:
        endbr64
        mov r10d, \id
        jmp .Lace_cb_common
    .endm
    "#,
    include_str!("stubs.inc"),
    dispatch = sym ace_av_cb_tramp_dispatch,
);

#[cfg(test)]
mod tests {
    use super::super::*;

    #[test]
    fn spilled_userdata_and_ninth_float() {
        let _serial = super::super::tests::SERIAL.lock().unwrap();
        fn verify(
            _: *mut (),
            _: ClosureRefV,
            _: &CallbackSig,
            args: &[BridgedArg],
        ) -> Result<Win64RawRet, (String, String)> {
            let mut sum = 0.;
            for (i, arg) in args.iter().enumerate() {
                let value = match arg {
                    BridgedArg::F64(v) => *v,
                    BridgedArg::I64(v) => *v as f64,
                    _ => unreachable!(),
                };
                assert_eq!(value, i as f64 + 1.);
                sum += value;
            }
            Ok(Win64RawRet {
                gp: 0,
                xmm: sum.to_bits(),
            })
        }
        let _hook = LiveAvHookGuard::push(std::ptr::null_mut(), verify);
        let sid = allocate_session_id(1);
        let register = |kind| {
            let mut params = vec![kind; 9];
            params.insert(1, CallbackVal::F64);
            let sig = CallbackSig {
                params,
                ret: CallbackVal::F64,
                userdata_pos: Some(9),
                mode: CallbackMode::Sync,
            };
            register_lease(
                sid,
                1,
                sig,
                ClosureRefV {
                    func: 0,
                    sig: 0,
                    env: 0,
                    gen: 1,
                },
                None,
            )
            .unwrap()
        };
        let a = register(CallbackVal::I64);
        let f: extern "C" fn(i64, f64, i64, i64, i64, i64, i64, i64, i64, u64, i64) -> f64 =
            unsafe { std::mem::transmute(a.fn_ptr) };
        assert_eq!(f(1, 2., 3, 4, 5, 6, 7, 8, 9, a.token, 10), 55.);
        let b = register(CallbackVal::F64);
        let g: extern "C" fn(f64, f64, f64, f64, f64, f64, f64, f64, f64, u64, f64) -> f64 =
            unsafe { std::mem::transmute(b.fn_ptr) };
        assert_eq!(g(1., 2., 3., 4., 5., 6., 7., 8., 9., b.token, 10.), 55.);
        drop_session(sid);
        assert!(f(1, 2., 3, 4, 5, 6, 7, 8, 9, a.token, 10).is_nan());
    }

    #[test]
    fn close_during_callback_keeps_exactly_the_inflight_snapshot() {
        let _serial = super::super::tests::SERIAL.lock().unwrap();
        struct Context {
            sid: u64,
            snapshot: std::sync::Weak<SendClosureSnapshot>,
        }
        fn close(
            ctx: *mut (),
            _: ClosureRefV,
            _: &CallbackSig,
            _: &[BridgedArg],
        ) -> Result<Win64RawRet, (String, String)> {
            let ctx = unsafe { &*(ctx as *const Context) };
            drop_session(ctx.sid);
            assert!(!session_has_active_callbacks(ctx.sid));
            assert_eq!(ctx.snapshot.strong_count(), 1);
            Ok(Win64RawRet { gp: 77, xmm: 0 })
        }
        let sid = allocate_session_id(1);
        let snapshot = Arc::new(SendClosureSnapshot {
            module: Arc::new(MirModule::new(crate::mir::OwnerScope {
                schema: "test".into(),
                module: "close".into(),
            })),
            func: 0,
            env_fields: vec![],
            limits: ExecLimits::default(),
            cancel: Arc::new(CancelFlag::new(false)),
        });
        let mut ctx = Context {
            sid,
            snapshot: Arc::downgrade(&snapshot),
        };
        let sig = CallbackSig {
            params: vec![],
            ret: CallbackVal::I32,
            userdata_pos: Some(0),
            mode: CallbackMode::Storable,
        };
        let a = register_lease(
            sid,
            1,
            sig,
            ClosureRefV {
                func: 0,
                sig: 0,
                env: 0,
                gen: 1,
            },
            Some(snapshot),
        )
        .unwrap();
        let _hook = LiveAvHookGuard::push(core::ptr::from_mut(&mut ctx).cast(), close);
        let call: extern "C" fn(u64) -> i32 = unsafe { std::mem::transmute(a.fn_ptr) };
        assert_eq!(call(a.token), 77);
        assert!(ctx.snapshot.upgrade().is_none());
        assert_eq!(call(a.token), i32::MIN);
    }
}
