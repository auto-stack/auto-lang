//! PLAN-1097 T-02: host-callable thunks for a loadable module's text leaves.
//!
//! A text leaf returns a `Str` — an owned `(ptr, len)` pair, two machine
//! return values under the private ABI (`cranelift_sig_of_for`). A host
//! cannot call that shape through a stable C frame, and the pointer is only
//! valid until the guest frees it. So the build gives every text leaf a
//! second export: a small cranelift function, linked INTO the module, that
//! calls the leaf, copies its bytes into a buffer the host provides and then
//! frees the guest's `Str` (the leaf allocated it; this is its only owner).
//!
//! Thunk frame (Windows x64 C ABI): `(out: i64, cap: i32) -> i32`.
//!
//! * the text's byte length when it fits (`len <= cap`), `0` for an empty
//!   text;
//! * `-len` when it does not — the host retries with a larger buffer;
//! * `i32::MIN + code` when the guest could not produce the text (the text
//!   runtime reports a failure as a null pointer with a negative code in
//!   place of the length). That value can never be a length or its negation,
//!   and nothing is copied from the null pointer.
//!
//! Nothing here is component semantics: the leaf is the shared lowering's
//! own function; the thunk only moves its result across the module edge.

use crate::{emit, MnError};
use ace_av_core::mir::MirModule;
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::types::{I32, I64, I8};
use cranelift_codegen::ir::{AbiParam, InstBuilder, Signature};
use cranelift_codegen::isa::CallConv;
use cranelift_module::{default_libcall_names, Linkage, Module};
use cranelift_object::{ObjectBuilder, ObjectModule};

/// Parameter carriers of a text thunk: `(out: i64, cap: i32)`.
pub const THUNK_PARAMS: [&str; 2] = ["i64", "i32"];
/// Result carrier of a text thunk: the byte length, its negation, or an
/// error offset from `i32::MIN`.
pub const THUNK_RESULT: [&str; 1] = ["i32"];

/// The thunk's export symbol for the text entry with `ordinal`.
pub fn text_thunk_symbol(ordinal: u32) -> String {
    format!("acmod.text.{ordinal}.v1")
}

/// Emit the text thunk of one text leaf as a relocatable COFF object.
///
/// `leaf` is the leaf's def name in `module`; `leaf_symbol` the export the
/// module already carries for it; `thunk_symbol` the thunk's own export.
pub fn emit_text_thunk_coff(
    module: &MirModule,
    leaf: &str,
    leaf_symbol: &str,
    thunk_symbol: &str,
) -> Result<Vec<u8>, MnError> {
    emit_text_thunk_lane(module, leaf, leaf_symbol, thunk_symbol, false)
}

/// PLAN-1165: the state-root lane's thunk — `(state, out, cap) -> i32`, the
/// leaf called with the same state word. The old return encoding is kept.
pub fn emit_text_thunk_coff_stateful(
    module: &MirModule,
    leaf: &str,
    leaf_symbol: &str,
    thunk_symbol: &str,
) -> Result<Vec<u8>, MnError> {
    emit_text_thunk_lane(module, leaf, leaf_symbol, thunk_symbol, true)
}

fn emit_text_thunk_lane(
    module: &MirModule,
    leaf: &str,
    leaf_symbol: &str,
    thunk_symbol: &str,
    stateful: bool,
) -> Result<Vec<u8>, MnError> {
    let func = module
        .funcs
        .iter()
        .find(|f| f.name == leaf)
        .ok_or_else(|| {
            MnError::Unsupported(
                "component-entry",
                format!("text leaf `{leaf}` is absent from the lowered closure"),
            )
        })?;
    // The MIR frame is what a text leaf must have (`() -> Str`); the state
    // word is a machine-ABI addition on top of it.
    let mir_sig = emit::cranelift_sig_of(module, func.sig)?;
    let returns: Vec<cranelift_codegen::ir::Type> =
        mir_sig.returns.iter().map(|r| r.value_type).collect();
    let leaf_sig = if stateful {
        emit::cranelift_sig_of_stateful(
            module,
            func.sig,
            cranelift_codegen::isa::CallConv::WindowsFastcall,
        )?
    } else {
        mir_sig.clone()
    };
    if !mir_sig.params.is_empty() || returns != [I64, I32] {
        return Err(MnError::Unsupported(
            "component-text-thunk",
            format!("text leaf `{leaf}` does not have the `() -> Str` frame a thunk can call"),
        ));
    }
    let isa = crate::acmod::release::isa()?;
    let builder = ObjectBuilder::new(isa, "mn8-acmod-text", default_libcall_names())
        .map_err(|e| MnError::Backend(format!("object builder: {e}")))?;
    let mut om = ObjectModule::new(builder);
    let leaf_id = om
        .declare_function(leaf_symbol, Linkage::Import, &leaf_sig)
        .map_err(|error| MnError::Backend(format!("declare {leaf_symbol}: {error}")))?;
    // The text runtime's free entry, the one the leaf's own units already
    // link against (`lower.rs`: `ac_rt_own_free(ptr)`).
    let free_sig = Signature {
        call_conv: CallConv::WindowsFastcall,
        params: vec![AbiParam::new(I64)],
        returns: Vec::new(),
    };
    let free_id = om
        .declare_function("ac_rt_own_free", Linkage::Import, &free_sig)
        .map_err(|error| MnError::Backend(format!("declare ac_rt_own_free: {error}")))?;
    let mut sig_params = Vec::new();
    if stateful {
        sig_params.push(AbiParam::new(I64));
    }
    sig_params.push(AbiParam::new(I64));
    sig_params.push(AbiParam::new(I32));
    let sig = Signature {
        call_conv: CallConv::WindowsFastcall,
        params: sig_params,
        returns: vec![AbiParam::new(I32)],
    };
    let thunk_id = om
        .declare_function(thunk_symbol, Linkage::Export, &sig)
        .map_err(|error| MnError::Backend(format!("declare {thunk_symbol}: {error}")))?;
    let mut ctx = om.make_context();
    ctx.func.signature = sig;
    {
        let mut fb_ctx = cranelift_frontend::FunctionBuilderContext::new();
        let mut fb = cranelift_frontend::FunctionBuilder::new(&mut ctx.func, &mut fb_ctx);
        let entry = fb.create_block();
        fb.append_block_params_for_function_params(entry);
        let live = fb.create_block();
        let faulted = fb.create_block();
        let again = fb.create_block();
        fb.append_block_param(again, I32);
        let copy = fb.create_block();
        let copied = fb.create_block();
        let too_small_free = fb.create_block();
        let too_small_done = fb.create_block();
        let too_small = fb.create_block();
        let fits_free = fb.create_block();
        let fits_done = fb.create_block();
        let fits = fb.create_block();

        fb.switch_to_block(entry);
        let (state, out, cap) = if stateful {
            (
                Some(fb.block_params(entry)[0]),
                fb.block_params(entry)[1],
                fb.block_params(entry)[2],
            )
        } else {
            (None, fb.block_params(entry)[0], fb.block_params(entry)[1])
        };
        let callee = om.declare_func_in_func(leaf_id, fb.func);
        let call = match state {
            Some(state) => fb.ins().call(callee, &[state]),
            None => fb.ins().call(callee, &[]),
        };
        // The leaf frame is `(ptr, len)` in every lane (PLAN-1165 B-3: a
        // text leaf carries no separate status word — its failure rides the
        // negative length channel and folds into `i32::MIN + code` below).
        let text = fb.inst_results(call);
        let ptr = text[0];
        let len = text[1];
        // A negative length is the runtime's error code with a null
        // pointer: report it, copy nothing, free nothing.
        let failed = fb.ins().icmp_imm(IntCC::SignedLessThan, len, 0);
        fb.ins().brif(failed, faulted, &[], live, &[]);

        fb.switch_to_block(live);
        let count = fb.ins().umin(len, cap);
        let zero = fb.ins().iconst(I32, 0);
        fb.ins().jump(again, &[zero.into()]);
        fb.switch_to_block(again);
        let index = fb.block_params(again)[0];
        let more = fb.ins().icmp(IntCC::UnsignedLessThan, index, count);
        fb.ins().brif(more, copy, &[], copied, &[]);
        fb.switch_to_block(copy);
        let offset = fb.ins().uextend(I64, index);
        let from = fb.ins().iadd(ptr, offset);
        let flags = cranelift_codegen::ir::MemFlags::new();
        let byte = fb.ins().load(I8, flags, from, 0);
        let to = fb.ins().iadd(out, offset);
        fb.ins().store(flags, byte, to, 0);
        let next = fb.ins().iadd_imm(index, 1);
        fb.ins().jump(again, &[next.into()]);

        // Release the guest's `Str` (unless the pointer is null), then hand
        // the result back. The two exits differ only in the value returned.
        fb.switch_to_block(copied);
        let overflow = fb.ins().icmp(IntCC::SignedGreaterThan, len, cap);
        fb.ins().brif(overflow, too_small_free, &[], fits_free, &[]);
        let free = om.declare_func_in_func(free_id, fb.func);
        for (free_block, done_block, target) in [
            (too_small_free, too_small_done, too_small),
            (fits_free, fits_done, fits),
        ] {
            fb.switch_to_block(free_block);
            let is_null = fb.ins().icmp_imm(IntCC::Equal, ptr, 0);
            let do_free = fb.create_block();
            fb.ins().brif(is_null, done_block, &[], do_free, &[]);
            fb.switch_to_block(do_free);
            fb.ins().call(free, &[ptr]);
            fb.ins().jump(done_block, &[]);
            fb.switch_to_block(done_block);
            fb.ins().jump(target, &[]);
        }
        fb.switch_to_block(too_small);
        let needed = fb.ins().ineg(len);
        fb.ins().return_(&[needed]);
        fb.switch_to_block(fits);
        fb.ins().return_(&[len]);

        fb.switch_to_block(faulted);
        // `i32::MIN + code`: outside the range any length can spell. A
        // guard/status failure rides the length channel as a bounded status
        // (`<= -100`), which folds in as its magnitude; a runtime error code
        // folds in as the negative value it already is.
        let is_status = fb.ins().icmp_imm(IntCC::SignedLessThanOrEqual, len, -100);
        let neg = fb.ins().ineg(len);
        let code = fb.ins().select(is_status, neg, len);
        let reported = fb.ins().iadd_imm(code, i32::MIN as i64);
        fb.ins().return_(&[reported]);
        fb.seal_all_blocks();
        fb.finalize();
    }
    om.define_function(thunk_id, &mut ctx)
        .map_err(|e| MnError::Backend(format!("define {thunk_symbol}: {e}")))?;
    om.finish()
        .emit()
        .map_err(|e| MnError::Backend(format!("emit text thunk {thunk_symbol}: {e}")))
}
