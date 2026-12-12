//! Bounded Win64 entry points callable from a statically linked host.

use crate::{emit, symbols, MnError};
use ace_av_core::mir::{MirInstr, MirModule, MirType, Terminator};
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::types::{I32, I64, I8};
use cranelift_codegen::ir::{AbiParam, InstBuilder, MemFlags, Signature};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext, Switch};
use cranelift_module::{default_libcall_names, Linkage, Module};
use cranelift_object::{ObjectBuilder, ObjectModule};

pub const DISPATCH_SYMBOL: &str = "ace_native_service_dispatch_v1";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Carrier {
    Int,
    Bool,
    Text,
}

pub struct Entry<'a> {
    pub function: &'a str,
    pub params: &'a [Carrier],
    pub result: Carrier,
}

fn reject(message: impl Into<String>) -> MnError {
    MnError::Unsupported("service-object", message.into())
}

fn carrier(module: &MirModule, ty: u32) -> Option<Carrier> {
    match module.types.get(ty as usize)? {
        MirType::I32 => Some(Carrier::Int),
        MirType::Bool => Some(Carrier::Bool),
        MirType::StrView => Some(Carrier::Text),
        _ => None,
    }
}

/// Return object files for the checked functions and a fixed C ABI dispatcher.
/// The host supplies initialized argument words and an output buffer. Text
/// words are a pointer followed by byte length. The dispatcher copies returned
/// bytes before returning, so no guest pointer escapes. The result slot carries
/// an i32 scalar or the byte length. Nonzero status invalidates that slot.
pub fn emit_objects(
    module: &MirModule,
    entries: &[Entry<'_>],
) -> Result<Vec<emit::UnitObject>, MnError> {
    ace_av_core::mir_verify::verify_mir(module)
        .map_err(|error| reject(format!("MIR verification failed: {error:?}")))?;
    if entries.is_empty()
        || !module.globals.is_empty()
        || !module.init.is_empty()
        || !module.imports.is_empty()
        || !module.host_imports.is_empty()
    {
        return Err(reject("expected entry points with no state or imports"));
    }
    // Bound execution even after request cancellation. This initial profile
    // has no calls, loops, external effects or owned values.
    for function in &module.funcs {
        if function.blocks.len() != 1
            || function.slots.len() > 64
            || function.env.is_some()
            || function
                .slots
                .iter()
                .any(|slot| carrier(module, slot.ty).is_none())
            || !matches!(function.blocks[0].term, Terminator::Return { .. })
            || function.blocks[0].instrs.len() > 64
            || function.blocks[0].instrs.iter().any(|instr| {
                !matches!(
                    instr,
                    MirInstr::Const { .. }
                        | MirInstr::Copy { .. }
                        | MirInstr::Bin { .. }
                        | MirInstr::Un { .. }
                        | MirInstr::BorrowEnd { .. }
                )
            })
        {
            return Err(reject(format!(
                "{} exceeds the bounded scalar and borrowed-text profile",
                function.name
            )));
        }
    }
    let mut signatures = Vec::with_capacity(entries.len());
    for entry in entries {
        let function = module
            .funcs
            .iter()
            .find(|f| f.name == entry.function)
            .ok_or_else(|| reject(format!("missing function {}", entry.function)))?;
        let sig = module
            .sig_of(function.sig)
            .ok_or_else(|| reject("missing function signature"))?;
        if entry.params.len() > 16
            || sig.params.iter().map(|ty| carrier(module, *ty)).ne(entry
                .params
                .iter()
                .copied()
                .map(Some))
            || carrier(module, sig.result) != Some(entry.result)
        {
            return Err(reject(format!(
                "{} has an incompatible call frame",
                entry.function
            )));
        }
        signatures.push((
            symbols::function_symbol(&module.owner, entry.function),
            emit::cranelift_sig_of_stateful(module, function.sig, emit::WINCALL)?,
        ));
    }
    let units = ace_av::cache::split_units(module).map_err(reject)?;
    let mut objects = units
        .iter()
        .map(emit::emit_program_unit_stateful)
        .collect::<Result<Vec<_>, _>>()?;
    objects.push(emit_dispatch(entries, &signatures)?);
    Ok(objects)
}

fn backend(error: impl std::fmt::Display) -> MnError {
    MnError::Backend(format!("service dispatcher: {error}"))
}

fn emit_dispatch(
    entries: &[Entry<'_>],
    signatures: &[(String, Signature)],
) -> Result<emit::UnitObject, MnError> {
    let mut object = ObjectModule::new(
        ObjectBuilder::new(emit::make_isa()?, "ace-service", default_libcall_names())
            .map_err(backend)?,
    );
    let mut ctx = object.make_context();
    ctx.func.signature.params = [I32, I64, I64, I32, I64].map(AbiParam::new).into();
    ctx.func.signature.returns.push(AbiParam::new(I32));
    let dispatch = object
        .declare_function(DISPATCH_SYMBOL, Linkage::Export, &ctx.func.signature)
        .map_err(backend)?;
    let mut builder_ctx = FunctionBuilderContext::new();
    let mut b = FunctionBuilder::new(&mut ctx.func, &mut builder_ctx);
    let start = b.create_block();
    let invalid = b.create_block();
    let blocks: Vec<_> = entries.iter().map(|_| b.create_block()).collect();
    b.append_block_params_for_function_params(start);
    b.switch_to_block(start);
    let [index, args, out, cap, result] =
        <[_; 5]>::try_from(b.block_params(start)).expect("fixed dispatch signature");
    let mut switch = Switch::new();
    for (index, block) in blocks.iter().enumerate() {
        switch.set_entry(index as u128, *block);
    }
    switch.emit(&mut b, index, invalid);
    b.switch_to_block(invalid);
    let bad = b.ins().iconst(I32, -1);
    b.ins().return_(&[bad]);
    let flags = MemFlags::new();
    for ((entry, block), (symbol, signature)) in entries.iter().zip(blocks).zip(signatures) {
        b.switch_to_block(block);
        let target = object
            .declare_function(symbol, Linkage::Import, signature)
            .map_err(backend)?;
        let target = object.declare_func_in_func(target, b.func);
        // The existing status-returning machine ABI has a state word.
        // Admission above guarantees there is no cell to access.
        let mut params = vec![b.ins().iconst(I64, 0)];
        let mut offset = 0;
        for carrier in entry.params {
            match carrier {
                Carrier::Text => {
                    params.push(b.ins().load(I64, flags, args, offset));
                    offset += 8;
                    params.push(b.ins().load(I32, flags, args, offset));
                }
                Carrier::Int | Carrier::Bool => params.push(b.ins().load(I32, flags, args, offset)),
            }
            offset += 8;
        }
        let call = b.ins().call(target, &params);
        let [first, second] =
            <[_; 2]>::try_from(b.inst_results(call)).expect("verified result ABI");
        if entry.result != Carrier::Text {
            b.ins().store(flags, second, result, 0);
            b.ins().return_(&[first]);
            continue;
        }
        let copy = b.create_block();
        let read = b.create_block();
        let done = b.create_block();
        b.append_block_param(copy, I32);
        let too_long = b.ins().icmp(IntCC::UnsignedGreaterThan, second, cap);
        let zero = b.ins().iconst(I32, 0);
        b.ins().brif(too_long, invalid, &[], copy, &[zero.into()]);
        b.switch_to_block(copy);
        let pos = b.block_params(copy)[0];
        let has_byte = b.ins().icmp(IntCC::UnsignedLessThan, pos, second);
        b.ins().brif(has_byte, read, &[], done, &[]);
        b.switch_to_block(read);
        let wide_pos = b.ins().uextend(I64, pos);
        let input = b.ins().iadd(first, wide_pos);
        let output = b.ins().iadd(out, wide_pos);
        let byte = b.ins().load(I8, flags, input, 0);
        b.ins().store(flags, byte, output, 0);
        let next = b.ins().iadd_imm(pos, 1);
        b.ins().jump(copy, &[next.into()]);
        b.switch_to_block(done);
        b.ins().store(flags, second, result, 0);
        b.ins().return_(&[zero]);
    }
    b.seal_all_blocks();
    b.finalize();
    object
        .define_function(dispatch, &mut ctx)
        .map_err(backend)?;
    Ok(emit::UnitObject {
        symbol: DISPATCH_SYMBOL.into(),
        bytes: object.finish().emit().map_err(backend)?,
        imports: signatures
            .iter()
            .map(|(symbol, _)| (symbol.clone(), symbol.clone()))
            .collect(),
    })
}
