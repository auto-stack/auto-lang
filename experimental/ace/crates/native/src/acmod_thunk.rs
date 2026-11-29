//! PLAN-1097 T-02: host-callable thunks for a loadable module's text leaves.
//!
//! A text leaf returns a `Str` — an owned `(ptr, len)` pair, two machine
//! return values under the private ABI (`cranelift_sig_of_for`). A host
//! cannot call that shape through a stable C frame, and the pointer is only
//! valid until the guest frees it. So the build gives every text leaf a
//! second export: a small cranelift function, linked INTO the module, that
//! calls the leaf and copies its bytes into a buffer the host provides.
//!
//! Thunk frame (Windows x64 C ABI): `(out: i64, cap: i32) -> i32`.
//!
//! * returns the text's byte length when it fits (`len <= cap`);
//! * returns `-len` when it does not, copying nothing the host can rely on —
//!   the host retries with a larger buffer;
//! * returns `0` for an empty text.
//!
//! Nothing here is component semantics: the leaf is the shared lowering's
//! own function; the thunk only moves its result across the module edge.

use crate::{emit, MnError};
use ace_av_core::mir::MirModule;
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::types::{I32, I64, I8};
use cranelift_codegen::ir::{AbiParam, InstBuilder, Signature, Value};
use cranelift_codegen::isa::CallConv;
use cranelift_module::{default_libcall_names, Linkage, Module};
use cranelift_object::{ObjectBuilder, ObjectModule};

/// Parameter carriers of a text thunk: `(out: i64, cap: i32)`.
pub const THUNK_PARAMS: [&str; 2] = ["i64", "i32"];
/// Result carrier of a text thunk: the byte length, or its negation.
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
    let leaf_sig = emit::cranelift_sig_of(module, func.sig)?;
    let returns: Vec<cranelift_codegen::ir::Type> =
        leaf_sig.returns.iter().map(|r| r.value_type).collect();
    if !leaf_sig.params.is_empty() || returns != [I64, I32] {
        return Err(MnError::Unsupported(
            "component-text-thunk",
            format!("text leaf `{leaf}` does not have the `() -> Str` frame a thunk can call"),
        ));
    }
    let isa = emit::make_isa()?;
    let builder = ObjectBuilder::new(isa, "mn8-acmod-text", default_libcall_names())
        .map_err(|e| MnError::Backend(format!("object builder: {e}")))?;
    let mut om = ObjectModule::new(builder);
    let leaf_id = om
        .declare_function(leaf_symbol, Linkage::Import, &leaf_sig)
        .map_err(|error| MnError::Backend(format!("declare {leaf_symbol}: {error}")))?;
    let sig = Signature {
        call_conv: CallConv::WindowsFastcall,
        params: vec![AbiParam::new(I64), AbiParam::new(I32)],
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
        let again = fb.create_block();
        fb.append_block_param(again, I32);
        let copy = fb.create_block();
        let copied = fb.create_block();
        let too_small = fb.create_block();
        let fits = fb.create_block();
        fb.switch_to_block(entry);
        let out = fb.block_params(entry)[0];
        let cap = fb.block_params(entry)[1];
        let callee = om.declare_func_in_func(leaf_id, fb.func);
        let call = fb.ins().call(callee, &[]);
        let text = fb.inst_results(call);
        let ptr = text[0];
        let len = text[1];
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
        fb.switch_to_block(copied);
        let overflow = fb.ins().icmp(IntCC::SignedGreaterThan, len, cap);
        fb.ins().brif(overflow, too_small, &[], fits, &[]);
        fb.switch_to_block(too_small);
        let needed = fb.ins().ineg(len);
        fb.ins().return_(&[needed]);
        fb.switch_to_block(fits);
        fb.ins().return_(&[len]);
        fb.seal_all_blocks();
        fb.finalize();
    }
    om.define_function(thunk_id, &mut ctx)
        .map_err(|e| MnError::Backend(format!("define {thunk_symbol}: {e}")))?;
    om.finish()
        .emit()
        .map_err(|e| MnError::Backend(format!("emit text thunk {thunk_symbol}: {e}")))
}
