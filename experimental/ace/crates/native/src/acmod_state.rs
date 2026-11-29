//! PLAN-1165 T-01: the state-root support exports of a stateful module.
//!
//! Three exports beyond the component entries themselves:
//!
//! * `acmod.state.size.v1 () -> i32` — the root's byte size. The layout is
//!   the module's own (prototype: one 8-byte slot per cell, in MIR global
//!   order); the host only allocates that many bytes.
//! * `acmod.state.release.v1 (state: i64) -> i32` — zero every cell. With
//!   owned values (B-2) this becomes the per-cell free pass; scalar cells
//!   only need the zeroing.
//! * `acmod.field.<n>.v1 (state: i64, out: i64, cap: i32, status: i64) -> i32`
//!   — read one field. The return value is the bytes written (`4`/`8`), or
//!   `0` with a negative status in `status` (the `i32` is then undefined).
//!
//! The layout is deliberately opaque to the host: no offsets go into the
//! receipt, so the module can change its layout without an ABI change.

use crate::{emit, MnError};
use ace_av_core::mir::MirModule;
use cranelift_codegen::ir::types;
use cranelift_codegen::ir::Type;
use cranelift_codegen::ir::{AbiParam, InstBuilder, Signature};
use cranelift_module::{default_libcall_names, Linkage, Module};
use cranelift_object::{ObjectBuilder, ObjectModule};

/// The state ABI tag of this lane.
pub const STATE_ABI: &str = "ac.state/1";
/// Prototype layout: one 8-byte slot per cell.
pub const CELL_STRIDE: u32 = 8;
/// `acmod.field.*` status: the host buffer is smaller than the carrier.
pub const FIELD_CAPACITY_STATUS: i32 = -30;

pub const STATE_SIZE_SYMBOL: &str = "acmod.state.size.v1";
pub const STATE_RELEASE_SYMBOL: &str = "acmod.state.release.v1";

/// The root's byte size for `module`.
pub fn state_size(module: &MirModule) -> u32 {
    (module.globals.len() as u32)
        .saturating_mul(CELL_STRIDE)
        .max(CELL_STRIDE)
}

/// The field-read export of cell `ordinal`.
pub fn field_entry_symbol(ordinal: u32) -> String {
    format!("acmod.field.{ordinal}.v1")
}

/// Emit `acmod.state.size.v1`, `acmod.state.release.v1` and one
/// `acmod.field.<n>.v1` per cell as a relocatable COFF object.
pub fn emit_state_support_coff(module: &MirModule) -> Result<Vec<u8>, MnError> {
    emit::admit_stateful_module(module)?;
    let isa = emit::make_isa()?;
    let builder = ObjectBuilder::new(isa, "mn8-state-root", default_libcall_names())
        .map_err(|e| MnError::Backend(format!("object builder: {e}")))?;
    let mut om = ObjectModule::new(builder);
    let conv = cranelift_codegen::isa::CallConv::WindowsFastcall;
    let sig = |params: Vec<AbiParam>, returns: Vec<AbiParam>| Signature {
        call_conv: conv,
        params,
        returns,
    };
    let size = state_size(module);

    // `acmod.state.size.v1`
    let size_sig = sig(vec![], vec![AbiParam::new(types::I32)]);
    let size_id = om
        .declare_function(STATE_SIZE_SYMBOL, Linkage::Export, &size_sig)
        .map_err(|e| MnError::Backend(format!("declare {STATE_SIZE_SYMBOL}: {e}")))?;
    let mut ctx = om.make_context();
    ctx.func.signature = size_sig;
    {
        let mut fb_ctx = cranelift_frontend::FunctionBuilderContext::new();
        let mut fb = cranelift_frontend::FunctionBuilder::new(&mut ctx.func, &mut fb_ctx);
        let entry = fb.create_block();
        fb.switch_to_block(entry);
        fb.append_block_params_for_function_params(entry);
        let value = fb.ins().iconst(types::I32, i64::from(size));
        fb.ins().return_(&[value]);
        fb.seal_all_blocks();
        fb.finalize();
    }
    om.define_function(size_id, &mut ctx)
        .map_err(|e| MnError::Backend(format!("define {STATE_SIZE_SYMBOL}: {e}")))?;

    // `acmod.state.release.v1 (state) -> i32`: zero every cell slot.
    let release_sig = sig(
        vec![AbiParam::new(types::I64)],
        vec![AbiParam::new(types::I32)],
    );
    let release_id = om
        .declare_function(STATE_RELEASE_SYMBOL, Linkage::Export, &release_sig)
        .map_err(|e| MnError::Backend(format!("declare {STATE_RELEASE_SYMBOL}: {e}")))?;
    let mut ctx = om.make_context();
    ctx.func.signature = release_sig;
    {
        let mut fb_ctx = cranelift_frontend::FunctionBuilderContext::new();
        let mut fb = cranelift_frontend::FunctionBuilder::new(&mut ctx.func, &mut fb_ctx);
        let entry = fb.create_block();
        fb.switch_to_block(entry);
        fb.append_block_params_for_function_params(entry);
        let state = fb.block_params(entry)[0];
        let zero = fb.ins().iconst(types::I64, 0);
        let flags = cranelift_codegen::ir::MemFlags::new();
        for ordinal in 0..module.globals.len() as u32 {
            let at = fb
                .ins()
                .iadd_imm(state, i64::from(ordinal) * i64::from(CELL_STRIDE));
            fb.ins().store(flags, zero, at, 0);
        }
        let ok = fb.ins().iconst(types::I32, 0);
        fb.ins().return_(&[ok]);
        fb.seal_all_blocks();
        fb.finalize();
    }
    om.define_function(release_id, &mut ctx)
        .map_err(|e| MnError::Backend(format!("define {STATE_RELEASE_SYMBOL}: {e}")))?;

    // One field-read export per cell.
    for (ordinal, global) in module.globals.iter().enumerate() {
        let carrier: Type = emit::scalar_global_carrier(module.types.get(global.ty as usize))
            .ok_or_else(|| {
                MnError::Unsupported(
                    "acmod.state.unsupported-carrier",
                    format!("cell `{}` has no scalar carrier in this step", global.name),
                )
            })?;
        let width = carrier.bytes();
        let symbol = field_entry_symbol(ordinal as u32);
        let field_sig = sig(
            vec![
                AbiParam::new(types::I64),
                AbiParam::new(types::I64),
                AbiParam::new(types::I32),
                AbiParam::new(types::I64),
            ],
            vec![AbiParam::new(types::I32)],
        );
        let id = om
            .declare_function(&symbol, Linkage::Export, &field_sig)
            .map_err(|e| MnError::Backend(format!("declare {symbol}: {e}")))?;
        let mut ctx = om.make_context();
        ctx.func.signature = field_sig;
        {
            let mut fb_ctx = cranelift_frontend::FunctionBuilderContext::new();
            let mut fb = cranelift_frontend::FunctionBuilder::new(&mut ctx.func, &mut fb_ctx);
            let entry = fb.create_block();
            let too_small = fb.create_block();
            let fits = fb.create_block();
            fb.switch_to_block(entry);
            fb.append_block_params_for_function_params(entry);
            let state = fb.block_params(entry)[0];
            let out = fb.block_params(entry)[1];
            let cap = fb.block_params(entry)[2];
            let status = fb.block_params(entry)[3];
            let flags = cranelift_codegen::ir::MemFlags::new();
            let at = fb
                .ins()
                .iadd_imm(state, i64::from(ordinal as u32) * i64::from(CELL_STRIDE));
            let value = fb.ins().load(carrier, flags, at, 0);
            let enough = fb.ins().icmp_imm(
                cranelift_codegen::ir::condcodes::IntCC::SignedGreaterThanOrEqual,
                cap,
                i64::from(width),
            );
            fb.ins().brif(enough, fits, &[], too_small, &[]);
            fb.switch_to_block(too_small);
            let code = fb
                .ins()
                .iconst(types::I32, i64::from(FIELD_CAPACITY_STATUS));
            // `status` is the host's `*mut i32`.
            fb.ins()
                .store(cranelift_codegen::ir::MemFlags::new(), code, status, 0);
            let zero = fb.ins().iconst(types::I32, 0);
            fb.ins().return_(&[zero]);
            fb.switch_to_block(fits);
            fb.ins().store(flags, value, out, 0);
            let written = fb.ins().iconst(types::I32, i64::from(width));
            fb.ins().return_(&[written]);
            fb.seal_all_blocks();
            fb.finalize();
        }
        om.define_function(id, &mut ctx)
            .map_err(|e| MnError::Backend(format!("define {symbol}: {e}")))?;
    }
    om.finish()
        .emit()
        .map_err(|e| MnError::Backend(format!("emit state support: {e}")))
}
