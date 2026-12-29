//! PLAN-947: the console/1 lane on the MIR-native backend.
//!
//! The lane reuses the AV console front door verbatim (front-door admit →
//! `compile_host_console_source` → `lower_checked_console` → `verify_mir` →
//! the ABC identity admission), then performs the native half of console/1:
//! per-run authorization through the SHARED `av-core` host contract
//! (structural credentials never carry authority), a per-function unit
//! split whose units carry their console declarations, `Console`-mode
//! emission (guest-side exact formatting + the per-call budget, one shim
//! dispatch per call), a shim object that keeps the cumulative run budget
//! and performs one atomic OS write per call, a real multi-object link and
//! a contained real PE run. Nothing wraps the old VM.

use crate::config::{
    CONSOLE_REJECT_EXIT_CODE, CONSOLE_RUN_BYTES_SYMBOL, CONSOLE_WRITE_SYMBOL, MAX_COFF_BYTES,
    RUN_BUDGET, START_SYMBOL, STREAM_CAP,
};
use crate::link_driver::{self, ObjectInput};
use crate::mn_target::TargetDesc;
use crate::{emit, symbols, MnError};
use ace_av_core::mir::{MirModule, MirType};
use ace_core::link::CaptureCaps;
use cranelift_codegen::ir::condcodes::IntCC;
use cranelift_codegen::ir::{
    AbiParam, InstBuilder, MemFlags, Signature, StackSlotData, StackSlotKind,
};
use cranelift_codegen::isa::CallConv;
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use cranelift_module::{default_libcall_names, Linkage, Module};
use cranelift_object::{ObjectBuilder, ObjectModule};
use std::path::Path;

/// One console-lane run observation (never expected values).
#[derive(Debug)]
pub struct ConsoleNativeRun {
    pub exit_code: Option<i32>,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// Stage/code pair of the shared front door (the same taxonomy the AV
/// console recipe reports).
#[derive(Debug)]
pub struct ConsoleDiag {
    pub stage: String,
    pub code: String,
    pub message: String,
}

/// Compile through the shared console front door and admit the ABC
/// identity exactly like the AV lane, returning the verified module MIR.
pub fn console_compile(src: &str, entry: &str) -> Result<MirModule, ConsoleDiag> {
    let program = ace_av::console_host::compile(src, entry).map_err(|d| ConsoleDiag {
        stage: d.stage,
        code: d.code,
        message: d.message,
    })?;
    let loaded = program.load().map_err(|d| ConsoleDiag {
        stage: d.stage,
        code: d.code,
        message: d.message,
    })?;
    Ok(loaded.module().clone())
}

/// PLAN-1170 T-05: a console/1 print of an `f64`/`f32` is formatted by the
/// text runtime (`ac_rt_own_console_f64` / `ac_rt_own_console_f32`), so a
/// module printing a float needs the same support lib as a text instruction
/// even when it carries no text instruction of its own.
fn console_float_print(i: &ace_av_core::mir::MirInstr, mir: &MirModule) -> bool {
    let ace_av_core::mir::MirInstr::HostCall { host, arg, .. } = i else {
        return false;
    };
    let console_symbol = mir
        .host_imports
        .get(*host as usize)
        .is_some_and(|h| ace_av_core::host::signature(&h.symbol).is_some());
    console_symbol
        && mir.funcs.iter().any(|f| {
            f.slots
                .get(*arg as usize)
                .and_then(|slot| mir.types.get(slot.ty as usize))
                .is_some_and(|ty| matches!(ty, MirType::F64 | MirType::F32))
        })
}

/// Per-run authorization + validation through the shared console/1 host
/// contract. An unauthorized run is rejected BEFORE any emission or
/// execution — dispatch count zero, no partial output (AC-02).
pub fn console_authorize(mir: &MirModule, grants: &[String]) -> Result<(), ConsoleDiag> {
    let reject = |code: &str, message: String| ConsoleDiag {
        stage: "admission".into(),
        code: code.into(),
        message,
    };
    ace_av_core::host::validate(mir).map_err(|e| reject(e.code, e.message))?;
    ace_av_core::host::authorize(mir, grants).map_err(|e| reject(e.code, e.message))?;
    Ok(())
}

const T_I32: cranelift_codegen::ir::types::Type = cranelift_codegen::ir::types::I32;
const T_I64: cranelift_codegen::ir::types::Type = cranelift_codegen::ir::types::I64;

/// Emit the console shim object: defines [`CONSOLE_WRITE_SYMBOL`] and the
/// cumulative run-byte counter. The shim performs one kernel32 `WriteFile`
/// per call (atomic per call) and enforces the console/1 budgets
/// defensively (the guest already enforced the per-call budget before
/// dispatch). Status: 0 written; 1 per-call budget; 2 cumulative budget;
/// 3 OS write failure.
pub fn emit_console_shim_coff() -> Result<Vec<u8>, MnError> {
    // A static package links this writer into the same optimized image.
    // Outside a package, isa() retains the standalone console defaults.
    let isa = crate::acmod::release::isa()?;
    let builder = ObjectBuilder::new(isa, "mn-console-shim", default_libcall_names())
        .map_err(|e| MnError::Backend(format!("object builder: {e}")))?;
    let mut om = ObjectModule::new(builder);
    let wincall = CallConv::WindowsFastcall;
    // HANDLE GetStdHandle(DWORD id)
    let gsh_sig = Signature {
        call_conv: wincall,
        params: vec![AbiParam::new(T_I32)],
        returns: vec![AbiParam::new(T_I64)],
    };
    let gsh = om
        .declare_function("GetStdHandle", Linkage::Import, &gsh_sig)
        .map_err(|e| MnError::Backend(format!("declare GetStdHandle: {e}")))?;
    // BOOL WriteFile(HANDLE, LPCVOID, DWORD, LPDWORD, LPOVERLAPPED)
    let wf_sig = Signature {
        call_conv: wincall,
        params: vec![
            AbiParam::new(T_I64),
            AbiParam::new(T_I64),
            AbiParam::new(T_I32),
            AbiParam::new(T_I64),
            AbiParam::new(T_I64),
        ],
        returns: vec![AbiParam::new(T_I32)],
    };
    let wf = om
        .declare_function("WriteFile", Linkage::Import, &wf_sig)
        .map_err(|e| MnError::Backend(format!("declare WriteFile: {e}")))?;
    let counter = om
        .declare_data(CONSOLE_RUN_BYTES_SYMBOL, Linkage::Export, true, false)
        .map_err(|e| MnError::Backend(format!("declare counter: {e}")))?;
    // i32 mn_console_write(i32 stream, i64 ptr, i64 len)
    let write_sig = Signature {
        call_conv: wincall,
        params: vec![
            AbiParam::new(T_I32),
            AbiParam::new(T_I64),
            AbiParam::new(T_I64),
        ],
        returns: vec![AbiParam::new(T_I32)],
    };
    let write_id = om
        .declare_function(CONSOLE_WRITE_SYMBOL, Linkage::Export, &write_sig)
        .map_err(|e| MnError::Backend(format!("declare {CONSOLE_WRITE_SYMBOL}: {e}")))?;
    let mut ctx = om.make_context();
    ctx.func.signature = write_sig;
    {
        let mut fbc = FunctionBuilderContext::new();
        let mut fb = FunctionBuilder::new(&mut ctx.func, &mut fbc);
        let blk = fb.create_block();
        fb.switch_to_block(blk);
        fb.seal_block(blk);
        fb.append_block_params_for_function_params(blk);
        let stream = fb.block_params(blk)[0];
        let ptr = fb.block_params(blk)[1];
        let len = fb.block_params(blk)[2];
        let ret = |fb: &mut FunctionBuilder, code: i64| {
            let v = fb.ins().iconst(T_I32, code);
            fb.ins().return_(&[v]);
        };
        // Defensive per-call budget re-check (the guest guards first).
        let call_cap = fb
            .ins()
            .iconst(T_I64, ace_av_core::host::MAX_CALL_BYTES as i64);
        let over = fb.ins().icmp(IntCC::UnsignedGreaterThan, len, call_cap);
        let bad_call = fb.create_block();
        let cont1 = fb.create_block();
        fb.ins().brif(over, bad_call, &[], cont1, &[]);
        fb.seal_block(bad_call);
        fb.seal_block(cont1);
        fb.switch_to_block(bad_call);
        ret(&mut fb, 1);
        fb.switch_to_block(cont1);
        // Cumulative run budget.
        let counter_in_func = om.declare_data_in_func(counter, fb.func);
        let counter_addr = fb.ins().symbol_value(T_I64, counter_in_func);
        let run = fb.ins().load(T_I64, MemFlags::trusted(), counter_addr, 0);
        let next = fb.ins().iadd(run, len);
        let run_cap = fb
            .ins()
            .iconst(T_I64, ace_av_core::host::MAX_RUN_BYTES as i64);
        let over_run = fb.ins().icmp(IntCC::UnsignedGreaterThan, next, run_cap);
        let bad_run = fb.create_block();
        let cont2 = fb.create_block();
        fb.ins().brif(over_run, bad_run, &[], cont2, &[]);
        fb.seal_block(bad_run);
        fb.seal_block(cont2);
        fb.switch_to_block(bad_run);
        ret(&mut fb, 2);
        fb.switch_to_block(cont2);
        // stream == 0 → STD_OUTPUT_HANDLE (-11) else STD_ERROR_HANDLE (-12).
        let zero = fb.ins().iconst(T_I32, 0);
        let is_out = fb.ins().icmp(IntCC::Equal, stream, zero);
        let id_out = fb.ins().iconst(T_I32, -11);
        let id_err = fb.ins().iconst(T_I32, -12);
        let id = fb.ins().select(is_out, id_out, id_err);
        let gsh_ref = om.declare_func_in_func(gsh, fb.func);
        let handle_call = fb.ins().call(gsh_ref, &[id]);
        let handle = fb.inst_results(handle_call)[0];
        let written =
            fb.create_sized_stack_slot(StackSlotData::new(StackSlotKind::ExplicitSlot, 4, 2));
        let written_addr = fb.ins().stack_addr(T_I64, written, 0);
        let len32 = fb.ins().ireduce(T_I32, len);
        let null = fb.ins().iconst(T_I64, 0);
        let wf_ref = om.declare_func_in_func(wf, fb.func);
        let call = fb
            .ins()
            .call(wf_ref, &[handle, ptr, len32, written_addr, null]);
        let ok = fb.inst_results(call)[0];
        let one = fb.ins().iconst(T_I32, 1);
        let ok_bit = fb.ins().icmp(IntCC::Equal, ok, one);
        let io_fail = fb.create_block();
        let cont3 = fb.create_block();
        fb.ins().brif(ok_bit, cont3, &[], io_fail, &[]);
        fb.seal_block(io_fail);
        fb.seal_block(cont3);
        fb.switch_to_block(io_fail);
        ret(&mut fb, 3);
        fb.switch_to_block(cont3);
        // Commit the counter only after a successful whole-line write.
        fb.ins().store(MemFlags::trusted(), next, counter_addr, 0);
        ret(&mut fb, 0);
        fb.finalize();
    }
    om.define_function(write_id, &mut ctx)
        .map_err(|e| MnError::Backend(format!("define {CONSOLE_WRITE_SYMBOL}: {e}")))?;
    let mut counter_init = cranelift_module::DataDescription::new();
    counter_init.define_zeroinit(8);
    om.define_data(counter, &counter_init)
        .map_err(|e| MnError::Backend(format!("define counter: {e}")))?;
    let product = om.finish();
    let bytes = product
        .emit()
        .map_err(|e| MnError::Backend(format!("emit shim object: {e}")))?;
    if bytes.len() > MAX_COFF_BYTES {
        return Err(MnError::Resource(
            "coff-size",
            format!(
                "console shim object {} bytes above the frozen cap",
                bytes.len()
            ),
        ));
    }
    Ok(bytes)
}

/// The console entry wrapper: `ac_start` calls the entry function and
/// forwards its i32 result to ExitProcess (a Unit entry exits 0). The
/// wrapper mirrors `emit_wrapper_coff` but admits the Unit result channel
/// the console profile allows.
pub fn emit_console_wrapper_coff(
    entry_symbol: &str,
    unit_result: bool,
) -> Result<Vec<u8>, MnError> {
    emit_console_wrapper_coff_with(entry_symbol, unit_result, false)
}

/// PLAN-1170 T-03 (D-1170-04): `emit_console_wrapper_coff` for an
/// ordinary-language program with error edges — the text runtime's
/// per-operation trace is switched off before the entry runs (the
/// uncaught-error marker must be the run's first stderr line) and the
/// wrapper calls `mn_lang_error_report` right after the entry returned: an
/// uncaught failure prints the marker line and exits 70, a clear record
/// forwards the entry's result unchanged.
pub fn emit_console_wrapper_coff_with(
    entry_symbol: &str,
    unit_result: bool,
    lang_error: bool,
) -> Result<Vec<u8>, MnError> {
    let isa = emit::make_isa()?;
    let builder = ObjectBuilder::new(isa, "mn-console-start", default_libcall_names())
        .map_err(|e| MnError::Backend(format!("object builder: {e}")))?;
    let mut om = ObjectModule::new(builder);
    let wincall = CallConv::WindowsFastcall;
    let entry_sig = Signature {
        call_conv: wincall,
        params: vec![],
        returns: if unit_result {
            vec![AbiParam::new(T_I32)]
        } else {
            vec![]
        },
    };
    let entry_id = om
        .declare_function(entry_symbol, Linkage::Import, &entry_sig)
        .map_err(|e| MnError::Backend(format!("declare entry {entry_symbol}: {e}")))?;
    let exit_sig = Signature {
        call_conv: wincall,
        params: vec![AbiParam::new(T_I32)],
        returns: vec![],
    };
    let exit_id = om
        .declare_function("ExitProcess", Linkage::Import, &exit_sig)
        .map_err(|e| MnError::Backend(format!("declare ExitProcess: {e}")))?;
    let start_sig = Signature {
        call_conv: wincall,
        params: vec![],
        returns: vec![],
    };
    // PLAN-1170 T-03: the language-error helpers of an error-edge program
    // (the text trace switch + the report).
    let ops_id = if lang_error {
        Some(
            om.declare_function(
                LANG_TRACE_OPS_SYMBOL,
                Linkage::Import,
                &Signature {
                    call_conv: wincall,
                    params: vec![AbiParam::new(T_I32)],
                    returns: vec![],
                },
            )
            .map_err(|e| MnError::Backend(format!("declare {LANG_TRACE_OPS_SYMBOL}: {e}")))?,
        )
    } else {
        None
    };
    let report_id = if lang_error {
        Some(
            om.declare_function(LANG_ERROR_REPORT_SYMBOL, Linkage::Import, &start_sig)
                .map_err(|e| {
                    MnError::Backend(format!("declare {LANG_ERROR_REPORT_SYMBOL}: {e}"))
                })?,
        )
    } else {
        None
    };
    let start_id = om
        .declare_function(START_SYMBOL, Linkage::Export, &start_sig)
        .map_err(|e| MnError::Backend(format!("declare {}: {e}", START_SYMBOL)))?;
    let mut ctx = om.make_context();
    ctx.func.signature = start_sig;
    {
        let mut fbc = FunctionBuilderContext::new();
        let mut fb = FunctionBuilder::new(&mut ctx.func, &mut fbc);
        let blk = fb.create_block();
        fb.switch_to_block(blk);
        fb.seal_block(blk);
        let entry_ref = om.declare_func_in_func(entry_id, fb.func);
        let exit_ref = om.declare_func_in_func(exit_id, fb.func);
        let ops_ref = ops_id.map(|id| om.declare_func_in_func(id, fb.func));
        let report_ref = report_id.map(|id| om.declare_func_in_func(id, fb.func));
        if let Some(ops_ref) = ops_ref {
            // The uncaught-error marker must be the run's FIRST stderr line
            // (the worker's `lang.error` transport reads no further): the
            // per-operation text trace is off before the entry runs.
            let off = fb.ins().iconst(T_I32, 0);
            fb.ins().call(ops_ref, &[off]);
        }
        if unit_result {
            let call = fb.ins().call(entry_ref, &[]);
            let result = fb.inst_results(call)[0];
            if let Some(report_ref) = report_ref {
                fb.ins().call(report_ref, &[]);
            }
            fb.ins().call(exit_ref, &[result]);
        } else {
            fb.ins().call(entry_ref, &[]);
            if let Some(report_ref) = report_ref {
                fb.ins().call(report_ref, &[]);
            }
            let zero = fb.ins().iconst(T_I32, 0);
            fb.ins().call(exit_ref, &[zero]);
        }
        fb.ins().return_(&[]);
        fb.finalize();
    }
    om.define_function(start_id, &mut ctx)
        .map_err(|e| MnError::Backend(format!("define {}: {e}", START_SYMBOL)))?;
    let product = om.finish();
    product
        .emit()
        .map_err(|e| MnError::Backend(format!("emit console wrapper: {e}")))
}

/// PLAN-1039: compile + link a verified `av.host-console/1` module without
/// executing yet, so callers can inspect PE imports or run under custom pipes.
pub fn console_native_build(
    mir: &MirModule,
    entry: &str,
    workdir: &Path,
) -> Result<link_driver::PeLink, MnError> {
    // Entry identity: the module entry names the exported unit symbol.
    let entry_unit = mir
        .funcs
        .get(mir.entry as usize)
        .ok_or_else(|| MnError::Unsupported("console.entry", "module entry missing".to_string()))?;
    if entry_unit.name != entry {
        return Err(MnError::Unsupported(
            "console.entry",
            format!("entry unit `{}` is not `{entry}`", entry_unit.name),
        ));
    }
    let entry_symbol = symbols::function_symbol(&mir.owner, entry);
    let unit_result = match mir.sig_of(entry_unit.sig) {
        Some(sig) => matches!(
            mir.types.get(sig.result as usize),
            Some(MirType::I32) | Some(MirType::Bool) | Some(MirType::Char)
        ),
        None => false,
    };
    let has_platform = mir.funcs.iter().any(|f| {
        f.blocks.iter().any(|b| {
            b.instrs
                .iter()
                .any(|i| matches!(i, ace_av_core::mir::MirInstr::PlatformCall { .. }))
        })
    });
    // PLAN-1041: the common output source carries real text ops
    // (`char_at` walks scalars for the UTF-8→UTF-16 conversion), so the
    // console lane links the owned-text domain runtime shim when any
    // text instruction is present (same support lib the owned lane uses).
    let has_text_ops = mir.funcs.iter().any(|f| {
        f.blocks.iter().any(|b| {
            b.instrs.iter().any(|i| {
                matches!(
                    i,
                    ace_av_core::mir::MirInstr::StrCharAt { .. }
                        | ace_av_core::mir::MirInstr::StrSlice { .. }
                        | ace_av_core::mir::MirInstr::StrConcat { .. }
                ) || console_float_print(i, mir)
            })
        })
    });
    let units = ace_av::cache::split_units(mir)
        .map_err(|e| MnError::Backend(format!("console split: {e}")))?;
    let mut objects = Vec::with_capacity(units.len() + 3);
    for (i, unit) in units.iter().enumerate() {
        let object = emit::emit_console_unit_coff(unit)?;
        objects.push(ObjectInput {
            name: format!("mn-console-unit-{i}"),
            bytes: object.bytes,
        });
    }
    objects.push(ObjectInput {
        name: "mn-console-shim".into(),
        bytes: emit_console_shim_coff()?,
    });
    if has_platform {
        objects.push(ObjectInput {
            name: "mn-platform-shim".into(),
            bytes: crate::platform_io::emit_platform_shim_coff()?,
        });
    }
    let wrapper = emit_console_wrapper_coff(&entry_symbol, unit_result)?;
    let support_libs = if has_text_ops {
        vec![ace_av::text_runtime::text_runtime_lib().map_err(MnError::Infra)?]
    } else {
        Vec::new()
    };
    link_driver::link_only(
        &objects,
        &wrapper,
        START_SYMBOL,
        workdir,
        &support_libs,
        "plan947-console-lane",
    )
}

/// The console/1 native lane: authorize per run → split → emit → link →
/// one contained real PE run. Exit codes: the entry result (success), 70
/// (the frozen mn trap), [`CONSOLE_REJECT_EXIT_CODE`] (console resource
/// rejection). Output capture is byte-exact.
pub fn console_native_run(
    mir: &MirModule,
    entry: &str,
    workdir: &Path,
) -> Result<ConsoleNativeRun, MnError> {
    let linked = console_native_build(mir, entry, workdir)?;
    let run = link_driver::run_pe(
        &linked.exe_path,
        RUN_BUDGET,
        CaptureCaps {
            stdout_max: STREAM_CAP,
            stderr_max: STREAM_CAP,
        },
    )?;
    Ok(ConsoleNativeRun {
        exit_code: run.exit_code,
        stdout: run.stdout,
        stderr: run.stderr,
    })
}

/// The console/1 native resource-reject exit (recipe reporting helper).
pub fn console_reject_exit() -> i32 {
    CONSOLE_REJECT_EXIT_CODE
}

// ---- PLAN-1040: the console/1 lane on the Linux x86-64 ELF target ------

/// Emit the Linux console shim object: `mn_console_write(stream, ptr, len)`
/// performs ONE raw `write` syscall per call (stream 0 → fd 1, else fd 2)
/// and enforces the console/1 budgets defensively. Status codes are the
/// frozen console-lane codes: 0 written; 1 per-call budget; 2 cumulative
/// budget; 3 OS write failure. Zero libc — the syscall goes through the
/// `mn_syscall3` stub of the linux support object.
pub fn emit_console_shim_elf() -> Result<Vec<u8>, MnError> {
    emit_console_shim_elf_for(TargetDesc::LINUX_X86_64)
}

pub(crate) fn emit_console_shim_elf_for(target: TargetDesc) -> Result<Vec<u8>, MnError> {
    let isa = emit::make_isa_for_target(target)?;
    let builder = ObjectBuilder::new(isa, "mn-console-shim-elf", default_libcall_names())
        .map_err(|e| MnError::Backend(format!("object builder: {e}")))?;
    let mut om = ObjectModule::new(builder);
    let sysv = CallConv::SystemV;
    // long mn_syscall3(long nr, long a1, long a2, long a3)
    let sc_sig = Signature {
        call_conv: sysv,
        params: vec![
            AbiParam::new(T_I64),
            AbiParam::new(T_I64),
            AbiParam::new(T_I64),
            AbiParam::new(T_I64),
        ],
        returns: vec![AbiParam::new(T_I64)],
    };
    let sc = om
        .declare_function("mn_syscall3", Linkage::Import, &sc_sig)
        .map_err(|e| MnError::Backend(format!("declare mn_syscall3: {e}")))?;
    let counter = om
        .declare_data(CONSOLE_RUN_BYTES_SYMBOL, Linkage::Export, true, false)
        .map_err(|e| MnError::Backend(format!("declare counter: {e}")))?;
    let write_sig = Signature {
        call_conv: sysv,
        params: vec![
            AbiParam::new(T_I32),
            AbiParam::new(T_I64),
            AbiParam::new(T_I64),
        ],
        returns: vec![AbiParam::new(T_I32)],
    };
    let write_id = om
        .declare_function(CONSOLE_WRITE_SYMBOL, Linkage::Export, &write_sig)
        .map_err(|e| MnError::Backend(format!("declare {CONSOLE_WRITE_SYMBOL}: {e}")))?;
    let mut ctx = om.make_context();
    ctx.func.signature = write_sig;
    {
        let mut fbc = FunctionBuilderContext::new();
        let mut fb = FunctionBuilder::new(&mut ctx.func, &mut fbc);
        let blk = fb.create_block();
        fb.switch_to_block(blk);
        fb.seal_block(blk);
        fb.append_block_params_for_function_params(blk);
        let stream = fb.block_params(blk)[0];
        let ptr = fb.block_params(blk)[1];
        let len = fb.block_params(blk)[2];
        let ret = |fb: &mut FunctionBuilder, code: i64| {
            let v = fb.ins().iconst(T_I32, code);
            fb.ins().return_(&[v]);
        };
        // Defensive per-call budget re-check (the guest guards first).
        let call_cap = fb
            .ins()
            .iconst(T_I64, ace_av_core::host::MAX_CALL_BYTES as i64);
        let over = fb.ins().icmp(IntCC::UnsignedGreaterThan, len, call_cap);
        let bad_call = fb.create_block();
        let cont1 = fb.create_block();
        fb.ins().brif(over, bad_call, &[], cont1, &[]);
        fb.seal_block(bad_call);
        fb.seal_block(cont1);
        fb.switch_to_block(bad_call);
        ret(&mut fb, 1);
        fb.switch_to_block(cont1);
        // Cumulative run budget.
        let counter_in_func = om.declare_data_in_func(counter, fb.func);
        let counter_addr = fb.ins().symbol_value(T_I64, counter_in_func);
        let run = fb.ins().load(T_I64, MemFlags::trusted(), counter_addr, 0);
        let next = fb.ins().iadd(run, len);
        let run_cap = fb
            .ins()
            .iconst(T_I64, ace_av_core::host::MAX_RUN_BYTES as i64);
        let over_run = fb.ins().icmp(IntCC::UnsignedGreaterThan, next, run_cap);
        let bad_run = fb.create_block();
        let cont2 = fb.create_block();
        fb.ins().brif(over_run, bad_run, &[], cont2, &[]);
        fb.seal_block(bad_run);
        fb.seal_block(cont2);
        fb.switch_to_block(bad_run);
        ret(&mut fb, 2);
        fb.switch_to_block(cont2);
        // stream == 0 → fd 1 (stdout) else fd 2 (stderr).
        let zero = fb.ins().iconst(T_I32, 0);
        let is_out = fb.ins().icmp(IntCC::Equal, stream, zero);
        let fd_out = fb.ins().iconst(T_I64, 1);
        let fd_err = fb.ins().iconst(T_I64, 2);
        let fd = fb.ins().select(is_out, fd_out, fd_err);
        let nr = fb
            .ins()
            .iconst(T_I64, target.linux_syscalls().unwrap().write as i64);
        let sc_ref = om.declare_func_in_func(sc, fb.func);
        let call = fb.ins().call(sc_ref, &[nr, fd, ptr, len]);
        let raw = fb.inst_results(call)[0];
        // errno interval -4095..=-1 → status 3; else commit counter, 0.
        let lo = fb.ins().iconst(T_I64, -4095);
        let hi = fb.ins().iconst(T_I64, -1);
        let ge_lo = fb.ins().icmp(IntCC::SignedGreaterThanOrEqual, raw, lo);
        let le_hi = fb.ins().icmp(IntCC::SignedLessThanOrEqual, raw, hi);
        let failed = fb.ins().band(ge_lo, le_hi);
        let io_fail = fb.create_block();
        let cont3 = fb.create_block();
        fb.ins().brif(failed, io_fail, &[], cont3, &[]);
        fb.seal_block(io_fail);
        fb.seal_block(cont3);
        fb.switch_to_block(io_fail);
        ret(&mut fb, 3);
        fb.switch_to_block(cont3);
        fb.ins().store(MemFlags::trusted(), next, counter_addr, 0);
        ret(&mut fb, 0);
        fb.finalize();
    }
    emit::prepare_elf_data(target, &mut ctx);
    om.define_function(write_id, &mut ctx)
        .map_err(|e| MnError::Backend(format!("define {CONSOLE_WRITE_SYMBOL}: {e}")))?;
    let mut counter_init = cranelift_module::DataDescription::new();
    counter_init.define_zeroinit(8);
    om.define_data(counter, &counter_init)
        .map_err(|e| MnError::Backend(format!("define counter: {e}")))?;
    let product = om.finish();
    let bytes = product
        .emit()
        .map_err(|e| MnError::Backend(format!("emit elf shim object: {e}")))?;
    if bytes.len() > MAX_COFF_BYTES {
        return Err(MnError::Resource(
            "coff-size",
            format!(
                "console elf shim object {} bytes above the frozen cap",
                bytes.len()
            ),
        ));
    }
    Ok(bytes)
}

/// The Linux console entry wrapper: `ac_start` calls the entry function
/// and forwards its i32 result to the raw `mn_exit` stub (`exit_group`)
/// — bit-exact, zero CRT. The process entry itself is the `_start`
/// trampoline of the linux support object (which then `call`s `ac_start`).
pub fn emit_console_wrapper_elf(entry_symbol: &str, unit_result: bool) -> Result<Vec<u8>, MnError> {
    emit_console_wrapper_elf_for(TargetDesc::LINUX_X86_64, entry_symbol, unit_result)
}

fn emit_console_wrapper_elf_for(
    target: TargetDesc,
    entry_symbol: &str,
    unit_result: bool,
) -> Result<Vec<u8>, MnError> {
    let isa = emit::make_isa_for_target(target)?;
    let builder = ObjectBuilder::new(isa, "mn-console-start-elf", default_libcall_names())
        .map_err(|e| MnError::Backend(format!("object builder: {e}")))?;
    let mut om = ObjectModule::new(builder);
    let sysv = CallConv::SystemV;
    let entry_sig = Signature {
        call_conv: sysv,
        params: vec![],
        returns: if unit_result {
            vec![AbiParam::new(T_I32)]
        } else {
            vec![]
        },
    };
    let entry_id = om
        .declare_function(entry_symbol, Linkage::Import, &entry_sig)
        .map_err(|e| MnError::Backend(format!("declare entry {entry_symbol}: {e}")))?;
    let exit_sig = Signature {
        call_conv: sysv,
        params: vec![AbiParam::new(T_I32)],
        returns: vec![],
    };
    let exit_id = om
        .declare_function(crate::config::LINUX_EXIT_SYMBOL, Linkage::Import, &exit_sig)
        .map_err(|e| MnError::Backend(format!("declare mn_exit: {e}")))?;
    let start_sig = Signature {
        call_conv: sysv,
        params: vec![],
        returns: vec![],
    };
    let start_id = om
        .declare_function(START_SYMBOL, Linkage::Export, &start_sig)
        .map_err(|e| MnError::Backend(format!("declare {START_SYMBOL}: {e}")))?;
    let mut ctx = om.make_context();
    ctx.func.signature = start_sig;
    {
        let mut fbc = FunctionBuilderContext::new();
        let mut fb = FunctionBuilder::new(&mut ctx.func, &mut fbc);
        let blk = fb.create_block();
        fb.switch_to_block(blk);
        fb.seal_block(blk);
        let entry_ref = om.declare_func_in_func(entry_id, fb.func);
        let exit_ref = om.declare_func_in_func(exit_id, fb.func);
        if unit_result {
            let call = fb.ins().call(entry_ref, &[]);
            let result = fb.inst_results(call)[0];
            fb.ins().call(exit_ref, &[result]);
        } else {
            fb.ins().call(entry_ref, &[]);
            let zero = fb.ins().iconst(T_I32, 0);
            fb.ins().call(exit_ref, &[zero]);
        }
        fb.ins().return_(&[]);
        fb.finalize();
    }
    om.define_function(start_id, &mut ctx)
        .map_err(|e| MnError::Backend(format!("define {START_SYMBOL}: {e}")))?;
    let product = om.finish();
    product
        .emit()
        .map_err(|e| MnError::Backend(format!("emit elf console wrapper: {e}")))
}

/// PLAN-1040: compile + link a verified `av.host-console/1` module to a
/// static ELF for the Linux x86-64 target WITHOUT executing — the caller
/// audits dependencies or runs it on native Linux.
/// Object set: per-function SystemV units + the raw linux support object
/// (`_start`/syscall stubs) + the ELF console shim + (when any
/// `PlatformCall` exists) the ELF platform shim + the ELF wrapper.
pub fn console_native_build_elf(
    mir: &MirModule,
    entry: &str,
    workdir: &Path,
) -> Result<link_driver::ElfLink, MnError> {
    console_native_build_elf_for_target(TargetDesc::LINUX_X86_64, mir, entry, workdir)
}

/// PLAN-1385: `console_native_build_elf` for an explicit checked target. A
/// Linux door: a target whose executable is not delivered is refused by
/// name, and so is the Windows target — before the module is touched, so no
/// unit, shim or support object is emitted for either.
/// `TargetDesc::LINUX_X86_64` is the legacy door exactly.
pub fn console_native_build_elf_for_target(
    target: crate::mn_target::TargetDesc,
    mir: &MirModule,
    entry: &str,
    workdir: &Path,
) -> Result<link_driver::ElfLink, MnError> {
    target.require_linux_door()?;
    if target == TargetDesc::LINUX_AARCH64 {
        ace_av_core::verify_mir(mir).map_err(|e| MnError::Admit("mir", format!("{e:?}")))?;
    }
    let entry_unit = mir
        .funcs
        .get(mir.entry as usize)
        .ok_or_else(|| MnError::Unsupported("console.entry", "module entry missing".to_string()))?;
    if entry_unit.name != entry {
        return Err(MnError::Unsupported(
            "console.entry",
            format!("entry unit `{}` is not `{entry}`", entry_unit.name),
        ));
    }
    let entry_symbol = symbols::function_symbol(&mir.owner, entry);
    let unit_result = match mir.sig_of(entry_unit.sig) {
        Some(sig) => matches!(
            mir.types.get(sig.result as usize),
            Some(MirType::I32) | Some(MirType::Bool) | Some(MirType::Char)
        ),
        None => false,
    };
    let has_platform = mir.funcs.iter().any(|f| {
        f.blocks.iter().any(|b| {
            b.instrs
                .iter()
                .any(|i| matches!(i, ace_av_core::mir::MirInstr::PlatformCall { .. }))
        })
    });
    // PLAN-1041: the common output source carries real text ops
    // (`char_at` walks scalars for the UTF-8→UTF-16 conversion), so the
    // console lane links the owned-text domain runtime shim when any
    // text instruction is present (same support lib the owned lane uses).
    let has_text_ops = mir.funcs.iter().any(|f| {
        f.blocks.iter().any(|b| {
            b.instrs.iter().any(|i| {
                matches!(
                    i,
                    ace_av_core::mir::MirInstr::StrCharAt { .. }
                        | ace_av_core::mir::MirInstr::StrSlice { .. }
                        | ace_av_core::mir::MirInstr::StrConcat { .. }
                ) || console_float_print(i, mir)
            })
        })
    });
    if target == TargetDesc::LINUX_AARCH64 {
        if !mir.sig_of(entry_unit.sig).is_some_and(|sig| {
            sig.params.is_empty()
                && (unit_result
                    || matches!(mir.types.get(sig.result as usize), Some(MirType::Unit)))
        }) {
            return Err(MnError::Unsupported(
                "console.entry",
                "expected () -> unit or i32 carrier".into(),
            ));
        }
    }
    let units = ace_av::cache::split_units(mir)
        .map_err(|e| MnError::Backend(format!("console split: {e}")))?;
    let mut objects = Vec::with_capacity(units.len() + 3);
    for (i, unit) in units.iter().enumerate() {
        let object = emit::emit_console_unit_elf_for_target(target, unit)?;
        objects.push(ObjectInput {
            name: format!("mn-console-unit-{i}"),
            bytes: object.bytes,
        });
    }
    objects.push(ObjectInput {
        name: "mn-linux-support".into(),
        bytes: crate::linux_support::emit_linux_support_object_for(target)?,
    });
    objects.push(ObjectInput {
        name: "mn-console-shim-elf".into(),
        bytes: emit_console_shim_elf_for(target)?,
    });
    if has_platform {
        objects.push(ObjectInput {
            name: "mn-platform-shim-elf".into(),
            bytes: crate::platform_io_linux::emit_platform_shim_elf_for(target, false)?,
        });
    }
    let wrapper = emit_console_wrapper_elf_for(target, &entry_symbol, unit_result)?;
    if target == TargetDesc::LINUX_AARCH64 {
        return link_driver::link_arm(
            &objects,
            &wrapper,
            workdir,
            link_driver::ArmRuntime::Console,
        );
    }
    let support_libs = if has_text_ops {
        vec![text_runtime_lib_musl()?]
    } else {
        Vec::new()
    };
    link_driver::link_elf_with_libs(
        &objects,
        &wrapper,
        crate::mn_target::MnOsTarget::LinuxGnu.link_entry(),
        workdir,
        &support_libs,
        "plan1040-linux-console-lane",
    )
}

/// The source-bound object is prepared before Linux execution or cross-linking.
fn text_runtime_lib_musl() -> Result<std::path::PathBuf, MnError> {
    let path = std::env::var_os("ACE_LINUX_TEXT_OBJECT")
        .map(std::path::PathBuf::from)
        .filter(|path| path.is_absolute() && path.is_file());
    path.ok_or_else(|| {
        MnError::Infra("PREPARATION_REQUIRED: ACE_LINUX_TEXT_OBJECT must name the prepared absolute Linux text object".into())
    })
}

/// Build and run the console ELF on the current Linux environment.
#[cfg(target_os = "linux")]
pub fn console_native_run_elf(
    mir: &MirModule,
    entry: &str,
    workdir: &Path,
) -> Result<ConsoleNativeRun, MnError> {
    let linked = console_native_build_elf(mir, entry, workdir)?;
    let run = crate::linux_exec::run_elf_console_lane(&linked.exe_path)?;
    if let Some(signal) = run.signal {
        return Err(MnError::Infra(format!(
            "console ELF terminated by signal {signal}"
        )));
    }
    Ok(ConsoleNativeRun {
        exit_code: run.exit_code,
        stdout: run.stdout,
        stderr: run.stderr,
    })
}

// ---- PLAN-1170 T-03 (D-1170-04): the language-error cell + report shim --
//
// A native language program that carries error edges (`Invoke` / `Raise` /
// `LangFail`) propagates a failure through ONE per-thread 24-byte record
// `{flag:i32, pad:i32, ptr:i64, len:i32, pad:i32}` reached through the single
// imported accessor `LANG_ERROR_SYMBOL`. The generic / collections / closures
// language lanes resolve it to the STATIC record this shim object defines;
// the scheduler language route resolves the same name to the scheduler
// runtime's THREAD-LOCAL record (tasks run on OS threads) and the shim
// forwards to it. `ptr/len` name one text-runtime-owned buffer holding the
// message bytes. A startup wrapper ends an uncaught failure through one of:
// - `mn_lang_error_report()` — prints and exits 73 itself (generic lane);
// - `mn_lang_error_pending()` + `mn_lang_error_print()` — the cell lanes,
//   which must still run their own exit audit before leaving with 73.
// Every helper ends with the trailer line `MN-LANG-EXIT <nonce>` as the
// LAST stderr line, written immediately before the exit 73. `<nonce>` is the
// worker's PER-REQUEST random nonce (`config::LANG_ERROR_TRAILER_PREFIX`,
// 16 lowercase hex digits): the object embeds it as a link-time data
// constant (`emit_lang_error_shim_coff`), the scheduler language route hands
// it to the runtime through `mn_sched_lang_nonce_set` before the entry runs.
// The worker's `lang.error` classification needs BOTH the exit
// (`config::LANG_ERROR_EXIT_CODE`) AND that trailer — for ITS nonce — as
// the last non-empty stderr line; the message is the stderr line right
// before the trailer, and guest output BEFORE the message does not break
// it. The nonce never enters the source, the environment or the command
// line. It DOES live in the guest's own image (this object / the scheduler
// wrapper's immediate), so the guarantee holds only for a guest that cannot
// read its own process or files: a link that embeds the nonce refuses the
// platform capabilities that could (`admit_lang_error_channel`). Inside that
// boundary a guest can forge neither the trailer nor the exit channel: one
// that forges the message line and returns 73 (or traps with 70) stays a
// plain exit (the wrappers switch the text runtime's per-operation trace off
// for such a program).
//
/// PLAN-1170 (T-07 review round 3): platform capabilities that could read the
/// link's own image (the nonce is a plaintext constant in it). A link that
/// embeds the nonce refuses them by name.
pub const LANG_ERROR_FORBIDDEN_CAPS: &[&str] =
    &["platform.mem", "platform.file", "platform.process"];

/// Refuse the image-reading platform capabilities on a link that embeds the
/// language-error nonce. `symbols` are the linked module's host imports.
pub fn admit_lang_error_channel<'a>(
    symbols: impl IntoIterator<Item = &'a str>,
) -> Result<(), crate::MnError> {
    for symbol in symbols {
        if let Some(spec) = ace_av_core::platform_io::lookup_symbol(symbol) {
            if LANG_ERROR_FORBIDDEN_CAPS
                .iter()
                .any(|cap| spec.capability.starts_with(cap))
            {
                return Err(crate::MnError::Unsupported(
                    "native.lang-error-channel",
                    format!(
                        "`{}` ({}) can read the program's own image, where the uncaught-error                          channel's per-request nonce lives; it is not admitted on a link                          that carries that channel",
                        symbol, spec.capability
                    ),
                ));
            }
        }
    }
    Ok(())
}

/// The accessor: `i64 mn_lang_error()` returns the address of the record.
pub const LANG_ERROR_SYMBOL: &str = "mn_lang_error";
/// `void mn_lang_error_report()`: the uncaught-error exit
/// (`config::LANG_ERROR_EXIT_CODE` + the marker line; a no-op on a clear
/// record).
pub const LANG_ERROR_REPORT_SYMBOL: &str = "mn_lang_error_report";
/// `i32 mn_lang_error_pending()`: 1 when a language error is pending, else 0.
pub const LANG_ERROR_PENDING_SYMBOL: &str = "mn_lang_error_pending";
/// `void mn_lang_error_print()`: prints the pending message's marker line
/// (and releases the buffer); a no-op on a clear record.
pub const LANG_ERROR_PRINT_SYMBOL: &str = "mn_lang_error_print";
/// `void mn_lang_error_trailer()`: writes the link's trailer line (the
/// embedded per-request nonce) to stderr — the cell lanes' wrapper calls it
/// right before its own `ExitProcess(73)`.
pub const LANG_ERROR_TRAILER_SYMBOL: &str = "mn_lang_error_trailer";
pub const LANG_EXIT_REPORT_SYMBOL: &str = "mn_lang_exit_report";
/// The scheduler runtime's thread-local record accessor (`i64
/// mn_sched_lang_error()`; the shim's `mn_lang_error` forwards to it on the
/// scheduler language route).
pub const LANG_ERROR_TLS_SYMBOL: &str = "mn_sched_lang_error";
/// `void mn_sched_lang_report()`: the scheduler runtime's own report over its
/// thread-local record (`sched: <message>`, `config::LANG_ERROR_EXIT_CODE`) —
/// the scheduler language route's wrapper and task thunks call it.
pub const LANG_ERROR_SCHED_REPORT_SYMBOL: &str = "mn_sched_lang_report";
/// `void mn_sched_lang_nonce_set(u64)`: hands the scheduler runtime the
/// request's language-error nonce (the scheduler language route's startup
/// wrapper calls it before the entry runs; the PLAN-1067 lane never does).
pub const LANG_ERROR_SCHED_NONCE_SYMBOL: &str = "mn_sched_lang_nonce_set";
/// The message line of an uncaught language error, `MN-LANG-ERROR: <message>`
/// (the worker strips this prefix; its trailer follows the line).
pub const LANG_ERROR_PREFIX: &[u8] = b"MN-LANG-ERROR: ";
/// The unit-cache axis a language-error program adds to every unit's
/// `flags` identity (the same unit emits differently in such a program).
pub const LANG_ERROR_CACHE_AXIS: &str = "langerr=1";
/// `void ac_rt_trace_ops(i32 on)` — the text runtime's per-operation trace
/// switch (off before a language-error program's entry runs).
pub const LANG_TRACE_OPS_SYMBOL: &str = "ac_rt_trace_ops";
/// Byte size of the error record `{flag, pad, ptr, len, pad}`.
pub const LANG_ERROR_RECORD_BYTES: usize = 24;

/// PLAN-1170 (round-2 review): call the language-error shim's
/// `LANG_ERROR_TRAILER_SYMBOL` at the builder's current position — it writes
/// the link's trailer line (the embedded per-request nonce) to stderr; the
/// cell lanes' wrapper (`collections_lower.rs`) calls this right before its
/// own `ExitProcess(73)`.
pub(crate) fn emit_lang_error_trailer_for(
    om: &mut ObjectModule,
    fb: &mut FunctionBuilder,
    call_conv: CallConv,
) -> Result<(), MnError> {
    let sig = Signature {
        call_conv,
        params: vec![],
        returns: vec![],
    };
    let f = lang_import(om, LANG_ERROR_TRAILER_SYMBOL, &sig)?;
    let f = om.declare_func_in_func(f, fb.func);
    fb.ins().call(f, &[]);
    Ok(())
}

/// One stderr write: `GetStdHandle(-12)` + `WriteFile` (the console shim's
/// kernel32 pair; no CRT).
pub(crate) fn write_stderr(
    om: &mut ObjectModule,
    fb: &mut FunctionBuilder,
    gsh: cranelift_module::FuncId,
    wf: cranelift_module::FuncId,
    ptr: cranelift_codegen::ir::Value,
    len: cranelift_codegen::ir::Value,
) {
    let err_id = fb.ins().iconst(T_I32, -12);
    let gsh_ref = om.declare_func_in_func(gsh, fb.func);
    let call = fb.ins().call(gsh_ref, &[err_id]);
    let handle = fb.inst_results(call)[0];
    let written = fb.create_sized_stack_slot(StackSlotData::new(StackSlotKind::ExplicitSlot, 4, 2));
    let written_addr = fb.ins().stack_addr(T_I64, written, 0);
    let null = fb.ins().iconst(T_I64, 0);
    let wf_ref = om.declare_func_in_func(wf, fb.func);
    fb.ins()
        .call(wf_ref, &[handle, ptr, len, written_addr, null]);
}

fn static_bytes(
    om: &mut ObjectModule,
    name: &str,
    bytes: &[u8],
) -> Result<cranelift_module::DataId, MnError> {
    let id = om
        .declare_data(name, Linkage::Local, false, false)
        .map_err(|e| MnError::Backend(format!("declare {name}: {e}")))?;
    let mut desc = cranelift_module::DataDescription::new();
    desc.define(bytes.to_vec().into_boxed_slice());
    om.define_data(id, &desc)
        .map_err(|e| MnError::Backend(format!("define {name}: {e}")))?;
    Ok(id)
}

fn lang_import(
    om: &mut ObjectModule,
    name: &str,
    sig: &Signature,
) -> Result<cranelift_module::FuncId, MnError> {
    om.declare_function(name, Linkage::Import, sig)
        .map_err(|e| MnError::Backend(format!("declare {name}: {e}")))
}

fn lang_export(
    om: &mut ObjectModule,
    name: &str,
    sig: &Signature,
) -> Result<cranelift_module::FuncId, MnError> {
    om.declare_function(name, Linkage::Export, sig)
        .map_err(|e| MnError::Backend(format!("declare {name}: {e}")))
}

/// Emit the language-error shim object: `LANG_ERROR_SYMBOL` (over the static
/// record, or forwarding to the link's thread-local accessor
/// `LANG_ERROR_TLS_SYMBOL` when `tls_cell` is set), `LANG_ERROR_REPORT_SYMBOL`,
/// `LANG_ERROR_PENDING_SYMBOL`, `LANG_ERROR_PRINT_SYMBOL` and
/// `LANG_ERROR_TRAILER_SYMBOL`. `nonce` is the worker's per-request language-
/// error nonce: the object embeds the trailer line it names
/// (`config::lang_error_trailer_line`) as a data constant. A guest that
/// cannot read its own image cannot know the nonce; the image-reading
/// platform capabilities are refused on such a link
/// (`admit_lang_error_channel`).
pub fn emit_lang_error_shim_coff(tls_cell: bool, nonce: u64) -> Result<Vec<u8>, MnError> {
    let isa = emit::make_isa()?;
    let builder = ObjectBuilder::new(isa, "mn-lang-error-shim", default_libcall_names())
        .map_err(|e| MnError::Backend(format!("object builder: {e}")))?;
    let mut om = ObjectModule::new(builder);
    let wincall = CallConv::WindowsFastcall;
    let cell_sig = Signature {
        call_conv: wincall,
        params: vec![],
        returns: vec![AbiParam::new(T_I64)],
    };
    let void_sig = Signature {
        call_conv: wincall,
        params: vec![],
        returns: vec![],
    };
    let pending_sig = Signature {
        call_conv: wincall,
        params: vec![],
        returns: vec![AbiParam::new(T_I32)],
    };
    // HANDLE GetStdHandle(DWORD id)
    let gsh = lang_import(
        &mut om,
        "GetStdHandle",
        &Signature {
            call_conv: wincall,
            params: vec![AbiParam::new(T_I32)],
            returns: vec![AbiParam::new(T_I64)],
        },
    )?;
    // BOOL WriteFile(HANDLE, LPCVOID, DWORD, LPDWORD, LPOVERLAPPED)
    let wf = lang_import(
        &mut om,
        "WriteFile",
        &Signature {
            call_conv: wincall,
            params: vec![
                AbiParam::new(T_I64),
                AbiParam::new(T_I64),
                AbiParam::new(T_I32),
                AbiParam::new(T_I64),
                AbiParam::new(T_I64),
            ],
            returns: vec![AbiParam::new(T_I32)],
        },
    )?;
    let exit = lang_import(
        &mut om,
        "ExitProcess",
        &Signature {
            call_conv: wincall,
            params: vec![AbiParam::new(T_I32)],
            returns: vec![],
        },
    )?;
    // The message buffer is a text-runtime owned block (`ac_rt_own_from_lit`)
    // on every lane: the print path releases it once it is on stderr and
    // lifts the idle-metadata pin a buffer that outlived the last frame left.
    let own_free = lang_import(
        &mut om,
        "ac_rt_own_free",
        &Signature {
            call_conv: wincall,
            params: vec![AbiParam::new(T_I64)],
            returns: vec![],
        },
    )?;
    let release_idle = lang_import(&mut om, "ac_rt_release_idle_metadata", &void_sig)?;
    let record = if tls_cell {
        None
    } else {
        Some(
            om.declare_data("mn_lang_error_record", Linkage::Local, false, false)
                .map_err(|e| MnError::Backend(format!("declare lang error record: {e}")))?,
        )
    };
    let cell = lang_export(&mut om, LANG_ERROR_SYMBOL, &cell_sig)?;
    let pending = lang_export(&mut om, LANG_ERROR_PENDING_SYMBOL, &pending_sig)?;
    let print = lang_export(&mut om, LANG_ERROR_PRINT_SYMBOL, &void_sig)?;
    let report = lang_export(&mut om, LANG_ERROR_REPORT_SYMBOL, &void_sig)?;
    let trailer_func = lang_export(&mut om, LANG_ERROR_TRAILER_SYMBOL, &void_sig)?;
    let prefix = static_bytes(&mut om, "mn_lang_error_prefix", LANG_ERROR_PREFIX)?;
    let trailer = static_bytes(
        &mut om,
        "mn_lang_error_trailer_bytes",
        crate::config::lang_error_trailer_line(nonce).as_bytes(),
    )?;
    let trailer_len = crate::config::lang_error_trailer_line(nonce).len() as i64;
    let newline = static_bytes(&mut om, "mn_lang_error_newline", b"\n")?;
    let backend = |e: cranelift_module::ModuleError| MnError::Backend(format!("{e:?}"));

    // ---- mn_lang_error(): the record address ---------------------------
    {
        let mut ctx = om.make_context();
        ctx.func.signature = cell_sig.clone();
        {
            let mut fbc = FunctionBuilderContext::new();
            let mut fb = FunctionBuilder::new(&mut ctx.func, &mut fbc);
            let blk = fb.create_block();
            fb.switch_to_block(blk);
            let addr = match record {
                Some(record) => {
                    let gv = om.declare_data_in_func(record, fb.func);
                    fb.ins().symbol_value(T_I64, gv)
                }
                None => {
                    // The link resolves the thread-local accessor under the
                    // scheduler runtime's own name.
                    let tls = lang_import(&mut om, LANG_ERROR_TLS_SYMBOL, &cell_sig)?;
                    let r = om.declare_func_in_func(tls, fb.func);
                    let call = fb.ins().call(r, &[]);
                    fb.inst_results(call)[0]
                }
            };
            fb.ins().return_(&[addr]);
            fb.seal_all_blocks();
            fb.finalize();
        }
        om.define_function(cell, &mut ctx).map_err(backend)?;
        if let Some(record) = record {
            let mut init = cranelift_module::DataDescription::new();
            init.define_zeroinit(LANG_ERROR_RECORD_BYTES);
            om.define_data(record, &init).map_err(backend)?;
        }
    }
    // ---- mn_lang_error_pending(): is a failure pending? ----------------
    {
        let mut ctx = om.make_context();
        ctx.func.signature = pending_sig.clone();
        {
            let mut fbc = FunctionBuilderContext::new();
            let mut fb = FunctionBuilder::new(&mut ctx.func, &mut fbc);
            let blk = fb.create_block();
            fb.switch_to_block(blk);
            let r = om.declare_func_in_func(cell, fb.func);
            let call = fb.ins().call(r, &[]);
            let addr = fb.inst_results(call)[0];
            let flag = fb.ins().load(T_I32, MemFlags::trusted(), addr, 0);
            let zero = fb.ins().iconst(T_I32, 0);
            let one = fb.ins().iconst(T_I32, 1);
            let set = fb.ins().icmp(IntCC::NotEqual, flag, zero);
            let bit = fb.ins().select(set, one, zero);
            fb.ins().return_(&[bit]);
            fb.seal_all_blocks();
            fb.finalize();
        }
        om.define_function(pending, &mut ctx).map_err(backend)?;
    }
    // ---- mn_lang_error_print(): the marker line ------------------------
    {
        let mut ctx = om.make_context();
        ctx.func.signature = void_sig.clone();
        {
            let mut fbc = FunctionBuilderContext::new();
            let mut fb = FunctionBuilder::new(&mut ctx.func, &mut fbc);
            let entry = fb.create_block();
            let set = fb.create_block();
            let clear = fb.create_block();
            fb.switch_to_block(entry);
            let r = om.declare_func_in_func(pending, fb.func);
            let call = fb.ins().call(r, &[]);
            let bit = fb.inst_results(call)[0];
            let zero = fb.ins().iconst(T_I32, 0);
            let is_set = fb.ins().icmp(IntCC::NotEqual, bit, zero);
            fb.ins().brif(is_set, set, &[], clear, &[]);
            fb.switch_to_block(clear);
            fb.ins().return_(&[]);
            fb.switch_to_block(set);
            let r = om.declare_func_in_func(cell, fb.func);
            let call = fb.ins().call(r, &[]);
            let addr = fb.inst_results(call)[0];
            let flags = MemFlags::trusted();
            let ptr = fb.ins().load(T_I64, flags, addr, 8);
            let len = fb.ins().load(T_I32, flags, addr, 16);
            let gv = om.declare_data_in_func(prefix, fb.func);
            let prefix_addr = fb.ins().symbol_value(T_I64, gv);
            let prefix_len = fb.ins().iconst(T_I32, LANG_ERROR_PREFIX.len() as i64);
            write_stderr(&mut om, &mut fb, gsh, wf, prefix_addr, prefix_len);
            write_stderr(&mut om, &mut fb, gsh, wf, ptr, len);
            let nl_gv = om.declare_data_in_func(newline, fb.func);
            let nl_addr = fb.ins().symbol_value(T_I64, nl_gv);
            let one = fb.ins().iconst(T_I32, 1);
            write_stderr(&mut om, &mut fb, gsh, wf, nl_addr, one);
            // The record is spent: release the message buffer (a non-null
            // one) and clear the record — the cell lanes' exit audit must
            // stay balanced.
            let null = fb.ins().iconst(T_I64, 0);
            let has = fb.ins().icmp(IntCC::NotEqual, ptr, null);
            let free = fb.create_block();
            let done = fb.create_block();
            fb.ins().brif(has, free, &[], done, &[]);
            fb.switch_to_block(free);
            let own_free = om.declare_func_in_func(own_free, fb.func);
            fb.ins().call(own_free, &[ptr]);
            fb.ins().jump(done, &[]);
            fb.switch_to_block(done);
            let zero32 = fb.ins().iconst(T_I32, 0);
            fb.ins().store(flags, zero32, addr, 0);
            fb.ins().store(flags, null, addr, 8);
            fb.ins().store(flags, zero32, addr, 16);
            let release = om.declare_func_in_func(release_idle, fb.func);
            fb.ins().call(release, &[]);
            fb.ins().return_(&[]);
            fb.seal_all_blocks();
            fb.finalize();
        }
        om.define_function(print, &mut ctx).map_err(backend)?;
    }
    // ---- mn_lang_error_trailer(): the link's trailer line --------------
    {
        let mut ctx = om.make_context();
        ctx.func.signature = void_sig.clone();
        {
            let mut fbc = FunctionBuilderContext::new();
            let mut fb = FunctionBuilder::new(&mut ctx.func, &mut fbc);
            let blk = fb.create_block();
            fb.switch_to_block(blk);
            let tr_gv = om.declare_data_in_func(trailer, fb.func);
            let tr_addr = fb.ins().symbol_value(T_I64, tr_gv);
            let tr_len = fb.ins().iconst(T_I32, trailer_len);
            write_stderr(&mut om, &mut fb, gsh, wf, tr_addr, tr_len);
            fb.ins().return_(&[]);
            fb.seal_all_blocks();
            fb.finalize();
        }
        om.define_function(trailer_func, &mut ctx)
            .map_err(backend)?;
    }

    // ---- mn_lang_error_report(): print + trailer + exit 73 --------------
    {
        let mut ctx = om.make_context();
        ctx.func.signature = void_sig.clone();
        {
            let mut fbc = FunctionBuilderContext::new();
            let mut fb = FunctionBuilder::new(&mut ctx.func, &mut fbc);
            let entry = fb.create_block();
            let fail = fb.create_block();
            let clear = fb.create_block();
            fb.switch_to_block(entry);
            let r = om.declare_func_in_func(pending, fb.func);
            let call = fb.ins().call(r, &[]);
            let bit = fb.inst_results(call)[0];
            let zero = fb.ins().iconst(T_I32, 0);
            let is_set = fb.ins().icmp(IntCC::NotEqual, bit, zero);
            fb.ins().brif(is_set, fail, &[], clear, &[]);
            fb.switch_to_block(clear);
            fb.ins().return_(&[]);
            fb.switch_to_block(fail);
            let print = om.declare_func_in_func(print, fb.func);
            fb.ins().call(print, &[]);
            // Round-2 review: the trailer is the LAST stderr line, written
            // right before the exit (no guest code runs in between).
            let trailer = om.declare_func_in_func(trailer_func, fb.func);
            fb.ins().call(trailer, &[]);
            let code = fb
                .ins()
                .iconst(T_I32, crate::config::LANG_ERROR_EXIT_CODE as i64);
            let exit = om.declare_func_in_func(exit, fb.func);
            fb.ins().call(exit, &[code]);
            fb.ins().return_(&[]);
            fb.seal_all_blocks();
            fb.finalize();
        }
        om.define_function(report, &mut ctx).map_err(backend)?;
    }
    let product = om.finish();
    let bytes = product
        .emit()
        .map_err(|e| MnError::Backend(format!("emit lang error shim: {e}")))?;
    if bytes.len() > MAX_COFF_BYTES {
        return Err(MnError::Resource(
            "coff-size",
            "language-error shim object above the frozen cap".into(),
        ));
    }
    Ok(bytes)
}

/// PLAN-1181: Linux System V ELF counterpart of `emit_lang_error_shim_coff`.
/// Writes stderr through `mn_syscall3(SYS_WRITE, 2, ptr, len)` and exits via
/// `mn_exit(73)` with zero libc imports.
pub fn emit_lang_error_shim_elf(tls_cell: bool, nonce: u64) -> Result<Vec<u8>, MnError> {
    emit_lang_error_shim_elf_for(TargetDesc::LINUX_X86_64, tls_cell, nonce)
}

pub fn emit_lang_error_shim_elf_for(
    target: TargetDesc,
    tls_cell: bool,
    nonce: u64,
) -> Result<Vec<u8>, MnError> {
    let isa = emit::make_isa_for_target(target)?;
    let sys = target
        .linux_syscalls()
        .ok_or_else(|| MnError::Unsupported("target", target.triple().into()))?;
    let builder = ObjectBuilder::new(isa, "mn-lang-error-shim-elf", default_libcall_names())
        .map_err(|e| MnError::Backend(format!("object builder: {e}")))?;
    let mut om = ObjectModule::new(builder);
    let sysv = CallConv::SystemV;
    let cell_sig = Signature {
        call_conv: sysv,
        params: vec![],
        returns: vec![AbiParam::new(T_I64)],
    };
    let void_sig = Signature {
        call_conv: sysv,
        params: vec![],
        returns: vec![],
    };
    let pending_sig = Signature {
        call_conv: sysv,
        params: vec![],
        returns: vec![AbiParam::new(T_I32)],
    };
    let sc3 = lang_import(
        &mut om,
        "mn_syscall3",
        &Signature {
            call_conv: sysv,
            params: vec![
                AbiParam::new(T_I64),
                AbiParam::new(T_I64),
                AbiParam::new(T_I64),
                AbiParam::new(T_I64),
            ],
            returns: vec![AbiParam::new(T_I64)],
        },
    )?;
    let exit = lang_import(
        &mut om,
        crate::config::LINUX_EXIT_SYMBOL,
        &Signature {
            call_conv: sysv,
            params: vec![AbiParam::new(T_I32)],
            returns: vec![],
        },
    )?;
    let own_free = lang_import(
        &mut om,
        "ac_rt_own_free",
        &Signature {
            call_conv: sysv,
            params: vec![AbiParam::new(T_I64)],
            returns: vec![],
        },
    )?;
    let release_idle = lang_import(&mut om, "ac_rt_release_idle_metadata", &void_sig)?;
    let record = if tls_cell {
        None
    } else {
        Some(
            om.declare_data("mn_lang_error_record", Linkage::Local, false, false)
                .map_err(|e| MnError::Backend(format!("declare lang error record: {e}")))?,
        )
    };
    let cell = lang_export(&mut om, LANG_ERROR_SYMBOL, &cell_sig)?;
    let pending = lang_export(&mut om, LANG_ERROR_PENDING_SYMBOL, &pending_sig)?;
    let print = lang_export(&mut om, LANG_ERROR_PRINT_SYMBOL, &void_sig)?;
    let report = lang_export(&mut om, LANG_ERROR_REPORT_SYMBOL, &void_sig)?;
    let trailer_func = lang_export(&mut om, LANG_ERROR_TRAILER_SYMBOL, &void_sig)?;
    let prefix = static_bytes(&mut om, "mn_lang_error_prefix", LANG_ERROR_PREFIX)?;
    let trailer = static_bytes(
        &mut om,
        "mn_lang_error_trailer_bytes",
        crate::config::lang_error_trailer_line(nonce).as_bytes(),
    )?;
    let trailer_len = crate::config::lang_error_trailer_line(nonce).len() as i64;
    let newline = static_bytes(&mut om, "mn_lang_error_newline", b"\n")?;
    let backend = |e: cranelift_module::ModuleError| MnError::Backend(format!("{e:?}"));

    let write_stderr_elf = |om: &mut ObjectModule,
                            fb: &mut FunctionBuilder,
                            ptr: cranelift_codegen::ir::Value,
                            len_i32: cranelift_codegen::ir::Value| {
        let nr = fb.ins().iconst(T_I64, sys.write as i64);
        let fd = fb.ins().iconst(T_I64, 2);
        let len64 = fb.ins().uextend(T_I64, len_i32);
        let r = om.declare_func_in_func(sc3, fb.func);
        fb.ins().call(r, &[nr, fd, ptr, len64]);
    };

    {
        let mut ctx = om.make_context();
        ctx.func.signature = cell_sig.clone();
        {
            let mut fbc = FunctionBuilderContext::new();
            let mut fb = FunctionBuilder::new(&mut ctx.func, &mut fbc);
            let blk = fb.create_block();
            fb.switch_to_block(blk);
            let addr = match record {
                Some(record) => {
                    let gv = om.declare_data_in_func(record, fb.func);
                    fb.ins().symbol_value(T_I64, gv)
                }
                None => {
                    let tls = lang_import(&mut om, LANG_ERROR_TLS_SYMBOL, &cell_sig)?;
                    let r = om.declare_func_in_func(tls, fb.func);
                    let call = fb.ins().call(r, &[]);
                    fb.inst_results(call)[0]
                }
            };
            fb.ins().return_(&[addr]);
            fb.seal_all_blocks();
            fb.finalize();
        }
        emit::prepare_elf_data(target, &mut ctx);
        om.define_function(cell, &mut ctx).map_err(backend)?;
        if let Some(record) = record {
            let mut init = cranelift_module::DataDescription::new();
            init.define_zeroinit(LANG_ERROR_RECORD_BYTES);
            om.define_data(record, &init).map_err(backend)?;
        }
    }
    {
        let mut ctx = om.make_context();
        ctx.func.signature = pending_sig.clone();
        {
            let mut fbc = FunctionBuilderContext::new();
            let mut fb = FunctionBuilder::new(&mut ctx.func, &mut fbc);
            let blk = fb.create_block();
            fb.switch_to_block(blk);
            let r = om.declare_func_in_func(cell, fb.func);
            let call = fb.ins().call(r, &[]);
            let addr = fb.inst_results(call)[0];
            let flag = fb.ins().load(T_I32, MemFlags::trusted(), addr, 0);
            let zero = fb.ins().iconst(T_I32, 0);
            let one = fb.ins().iconst(T_I32, 1);
            let set = fb.ins().icmp(IntCC::NotEqual, flag, zero);
            let bit = fb.ins().select(set, one, zero);
            fb.ins().return_(&[bit]);
            fb.seal_all_blocks();
            fb.finalize();
        }
        emit::prepare_elf_data(target, &mut ctx);
        om.define_function(pending, &mut ctx).map_err(backend)?;
    }
    {
        let mut ctx = om.make_context();
        ctx.func.signature = void_sig.clone();
        {
            let mut fbc = FunctionBuilderContext::new();
            let mut fb = FunctionBuilder::new(&mut ctx.func, &mut fbc);
            let entry = fb.create_block();
            let set = fb.create_block();
            let clear = fb.create_block();
            fb.switch_to_block(entry);
            let r = om.declare_func_in_func(pending, fb.func);
            let call = fb.ins().call(r, &[]);
            let bit = fb.inst_results(call)[0];
            let zero = fb.ins().iconst(T_I32, 0);
            let is_set = fb.ins().icmp(IntCC::NotEqual, bit, zero);
            fb.ins().brif(is_set, set, &[], clear, &[]);
            fb.switch_to_block(clear);
            fb.ins().return_(&[]);
            fb.switch_to_block(set);
            let r = om.declare_func_in_func(cell, fb.func);
            let call = fb.ins().call(r, &[]);
            let addr = fb.inst_results(call)[0];
            let flags = MemFlags::trusted();
            let ptr = fb.ins().load(T_I64, flags, addr, 8);
            let len = fb.ins().load(T_I32, flags, addr, 16);
            let gv = om.declare_data_in_func(prefix, fb.func);
            let prefix_addr = fb.ins().symbol_value(T_I64, gv);
            let prefix_len = fb.ins().iconst(T_I32, LANG_ERROR_PREFIX.len() as i64);
            write_stderr_elf(&mut om, &mut fb, prefix_addr, prefix_len);
            write_stderr_elf(&mut om, &mut fb, ptr, len);
            let nl_gv = om.declare_data_in_func(newline, fb.func);
            let nl_addr = fb.ins().symbol_value(T_I64, nl_gv);
            let one = fb.ins().iconst(T_I32, 1);
            write_stderr_elf(&mut om, &mut fb, nl_addr, one);
            let null = fb.ins().iconst(T_I64, 0);
            let has = fb.ins().icmp(IntCC::NotEqual, ptr, null);
            let free = fb.create_block();
            let done = fb.create_block();
            fb.ins().brif(has, free, &[], done, &[]);
            fb.switch_to_block(free);
            let own_free = om.declare_func_in_func(own_free, fb.func);
            fb.ins().call(own_free, &[ptr]);
            fb.ins().jump(done, &[]);
            fb.switch_to_block(done);
            let zero32 = fb.ins().iconst(T_I32, 0);
            fb.ins().store(flags, zero32, addr, 0);
            fb.ins().store(flags, null, addr, 8);
            fb.ins().store(flags, zero32, addr, 16);
            let release = om.declare_func_in_func(release_idle, fb.func);
            fb.ins().call(release, &[]);
            fb.ins().return_(&[]);
            fb.seal_all_blocks();
            fb.finalize();
        }
        emit::prepare_elf_data(target, &mut ctx);
        om.define_function(print, &mut ctx).map_err(backend)?;
    }
    {
        let mut ctx = om.make_context();
        ctx.func.signature = void_sig.clone();
        {
            let mut fbc = FunctionBuilderContext::new();
            let mut fb = FunctionBuilder::new(&mut ctx.func, &mut fbc);
            let blk = fb.create_block();
            fb.switch_to_block(blk);
            let tr_gv = om.declare_data_in_func(trailer, fb.func);
            let tr_addr = fb.ins().symbol_value(T_I64, tr_gv);
            let tr_len = fb.ins().iconst(T_I32, trailer_len);
            write_stderr_elf(&mut om, &mut fb, tr_addr, tr_len);
            fb.ins().return_(&[]);
            fb.seal_all_blocks();
            fb.finalize();
        }
        emit::prepare_elf_data(target, &mut ctx);
        om.define_function(trailer_func, &mut ctx)
            .map_err(backend)?;
    }
    {
        let mut ctx = om.make_context();
        ctx.func.signature = void_sig.clone();
        {
            let mut fbc = FunctionBuilderContext::new();
            let mut fb = FunctionBuilder::new(&mut ctx.func, &mut fbc);
            let entry = fb.create_block();
            let fail = fb.create_block();
            let clear = fb.create_block();
            fb.switch_to_block(entry);
            let r = om.declare_func_in_func(pending, fb.func);
            let call = fb.ins().call(r, &[]);
            let bit = fb.inst_results(call)[0];
            let zero = fb.ins().iconst(T_I32, 0);
            let is_set = fb.ins().icmp(IntCC::NotEqual, bit, zero);
            fb.ins().brif(is_set, fail, &[], clear, &[]);
            fb.switch_to_block(clear);
            fb.ins().return_(&[]);
            fb.switch_to_block(fail);
            let print = om.declare_func_in_func(print, fb.func);
            fb.ins().call(print, &[]);
            let trailer = om.declare_func_in_func(trailer_func, fb.func);
            fb.ins().call(trailer, &[]);
            let code = fb
                .ins()
                .iconst(T_I32, crate::config::LANG_ERROR_EXIT_CODE as i64);
            let exit = om.declare_func_in_func(exit, fb.func);
            fb.ins().call(exit, &[code]);
            fb.ins().return_(&[]);
            fb.seal_all_blocks();
            fb.finalize();
        }
        emit::prepare_elf_data(target, &mut ctx);
        om.define_function(report, &mut ctx).map_err(backend)?;
    }
    let product = om.finish();
    let bytes = product
        .emit()
        .map_err(|e| MnError::Backend(format!("emit lang error shim elf: {e}")))?;
    if bytes.len() > MAX_COFF_BYTES {
        return Err(MnError::Resource(
            "coff-size",
            "language-error elf shim object above the frozen cap".into(),
        ));
    }
    Ok(bytes)
}

/// PLAN-1258: Linux System V ELF shim exporting `mn_lang_exit_report(code: i32)`.
/// For normal POSIX exits `0..=255`, returns immediately with zero stderr output.
/// For wide or negative 32-bit `i32` exits (`code < 0 || code > 255`), writes
/// `MN-LANG-EXIT <16-hex-nonce> <8-lowercase-hex-u32>\n` to stderr via
/// `mn_syscall3(SYS_WRITE, 2, ptr, 39)` so the Linux runner can verify the
/// full 32-bit signed exit code without OS 8-bit truncation loss.
pub fn emit_lang_exit_shim_elf(nonce: u64) -> Result<Vec<u8>, MnError> {
    emit_lang_exit_shim_elf_for(TargetDesc::LINUX_X86_64, nonce)
}

pub fn emit_lang_exit_shim_elf_for(target: TargetDesc, nonce: u64) -> Result<Vec<u8>, MnError> {
    let isa = emit::make_isa_for_target(target)?;
    let builder = ObjectBuilder::new(isa, "mn-lang-exit-shim-elf", default_libcall_names())
        .map_err(|e| MnError::Backend(format!("object builder: {e}")))?;
    let mut om = ObjectModule::new(builder);
    let sysv = CallConv::SystemV;
    let sig = Signature {
        call_conv: sysv,
        params: vec![AbiParam::new(T_I32)],
        returns: vec![],
    };
    let sc3 = lang_import(
        &mut om,
        "mn_syscall3",
        &Signature {
            call_conv: sysv,
            params: vec![
                AbiParam::new(T_I64),
                AbiParam::new(T_I64),
                AbiParam::new(T_I64),
                AbiParam::new(T_I64),
            ],
            returns: vec![AbiParam::new(T_I64)],
        },
    )?;
    let report = lang_export(&mut om, LANG_EXIT_REPORT_SYMBOL, &sig)?;
    let prefix_str = format!("MN-LANG-EXIT {nonce:016x} ");
    debug_assert_eq!(prefix_str.len(), 30);
    let prefix = static_bytes(&mut om, "mn_lang_exit_prefix", prefix_str.as_bytes())?;
    let hex_digits = static_bytes(&mut om, "mn_lang_exit_hex", b"0123456789abcdef")?;
    let backend = |e: cranelift_module::ModuleError| MnError::Backend(format!("{e:?}"));

    {
        let mut ctx = om.make_context();
        ctx.func.signature = sig;
        let slot = ctx
            .func
            .create_sized_stack_slot(cranelift_codegen::ir::StackSlotData::new(
                cranelift_codegen::ir::StackSlotKind::ExplicitSlot,
                40,
                0,
            ));
        {
            let mut fbc = FunctionBuilderContext::new();
            let mut fb = FunctionBuilder::new(&mut ctx.func, &mut fbc);
            let entry = fb.create_block();
            fb.append_block_params_for_function_params(entry);
            let wide = fb.create_block();
            let done = fb.create_block();
            fb.switch_to_block(entry);
            let code = fb.block_params(entry)[0];
            let is_wide = fb.ins().icmp_imm(IntCC::UnsignedGreaterThan, code, 255);
            fb.ins().brif(is_wide, wide, &[], done, &[]);

            fb.switch_to_block(done);
            fb.ins().return_(&[]);

            fb.switch_to_block(wide);
            let buf = fb.ins().stack_addr(T_I64, slot, 0);
            let p_gv = om.declare_data_in_func(prefix, fb.func);
            let p_ptr = fb.ins().global_value(T_I64, p_gv);
            for offset in [0_i32, 8, 16] {
                let v = fb.ins().load(
                    T_I64,
                    cranelift_codegen::ir::MemFlags::trusted(),
                    p_ptr,
                    offset,
                );
                fb.ins()
                    .store(cranelift_codegen::ir::MemFlags::trusted(), v, buf, offset);
            }
            let tail4 = fb
                .ins()
                .load(T_I32, cranelift_codegen::ir::MemFlags::trusted(), p_ptr, 24);
            fb.ins()
                .store(cranelift_codegen::ir::MemFlags::trusted(), tail4, buf, 24);
            let tail2 = fb.ins().load(
                cranelift_codegen::ir::types::I16,
                cranelift_codegen::ir::MemFlags::trusted(),
                p_ptr,
                28,
            );
            fb.ins()
                .store(cranelift_codegen::ir::MemFlags::trusted(), tail2, buf, 28);

            let h_gv = om.declare_data_in_func(hex_digits, fb.func);
            let h_ptr = fb.ins().global_value(T_I64, h_gv);
            for i in 0..8_i32 {
                let shift = (7 - i) * 4;
                let shifted = if shift == 0 {
                    code
                } else {
                    fb.ins().ushr_imm(code, shift as i64)
                };
                let nibble = fb.ins().band_imm(shifted, 0xf);
                let nibble64 = fb.ins().uextend(T_I64, nibble);
                let ch_ptr = fb.ins().iadd(h_ptr, nibble64);
                let ch = fb.ins().load(
                    cranelift_codegen::ir::types::I8,
                    cranelift_codegen::ir::MemFlags::trusted(),
                    ch_ptr,
                    0,
                );
                fb.ins()
                    .store(cranelift_codegen::ir::MemFlags::trusted(), ch, buf, 30 + i);
            }
            let nl = fb
                .ins()
                .iconst(cranelift_codegen::ir::types::I8, b'\n' as i64);
            fb.ins()
                .store(cranelift_codegen::ir::MemFlags::trusted(), nl, buf, 38);

            let nr = fb
                .ins()
                .iconst(T_I64, target.linux_syscalls().unwrap().write as i64);
            let fd = fb.ins().iconst(T_I64, 2);
            let len = fb.ins().iconst(T_I64, 39);
            let r = om.declare_func_in_func(sc3, fb.func);
            fb.ins().call(r, &[nr, fd, buf, len]);
            fb.ins().return_(&[]);
            fb.seal_all_blocks();
            fb.finalize();
        }
        emit::prepare_elf_data(target, &mut ctx);
        om.define_function(report, &mut ctx).map_err(backend)?;
    }
    let product = om.finish();
    let bytes = product
        .emit()
        .map_err(|e| MnError::Backend(format!("emit lang exit shim elf: {e}")))?;
    if bytes.len() > MAX_COFF_BYTES {
        return Err(MnError::Resource(
            "coff-size",
            "language-exit elf shim object above the frozen cap".into(),
        ));
    }
    Ok(bytes)
}

/// Linux scalar TrapProbe observation shim: `mn_typed_trap(reason)` writes
/// the authenticated `MN-LANG-TRAP <nonce> <label>` line for the bounded
/// native trap reason and exits with the frozen trap code 70.  The values
/// are the same `native::typed_entry::trap_label` mapping as the Windows
/// trap probe; no guest output can forge the diagnosis without the link's
/// nonce.  This object is linked only into the scalar TrapProbe ELF, not into
/// ordinary language-error shims.
pub fn emit_lang_trap_shim_elf(nonce: u64) -> Result<Vec<u8>, MnError> {
    emit_lang_trap_shim_elf_for(TargetDesc::LINUX_X86_64, nonce)
}

pub(crate) fn emit_lang_trap_shim_elf_for(
    target: TargetDesc,
    nonce: u64,
) -> Result<Vec<u8>, MnError> {
    use cranelift_codegen::ir::TrapCode;
    let isa = emit::make_isa_for_target(target)?;
    let builder = ObjectBuilder::new(isa, "mn-lang-trap-shim-elf", default_libcall_names())
        .map_err(|e| MnError::Backend(format!("object builder: {e}")))?;
    let mut om = ObjectModule::new(builder);
    let sysv = CallConv::SystemV;
    let trap_sig = Signature {
        call_conv: sysv,
        params: vec![AbiParam::new(T_I32)],
        returns: vec![],
    };
    let sc3 = lang_import(
        &mut om,
        "mn_syscall3",
        &Signature {
            call_conv: sysv,
            params: vec![
                AbiParam::new(T_I64),
                AbiParam::new(T_I64),
                AbiParam::new(T_I64),
                AbiParam::new(T_I64),
            ],
            returns: vec![AbiParam::new(T_I64)],
        },
    )?;
    let exit = lang_import(
        &mut om,
        crate::config::LINUX_EXIT_SYMBOL,
        &Signature {
            call_conv: sysv,
            params: vec![AbiParam::new(T_I32)],
            returns: vec![],
        },
    )?;
    let trap = lang_export(&mut om, "mn_typed_trap", &trap_sig)?;
    let mut lines = Vec::new();
    for code in 1..=9u32 {
        let label = crate::typed_entry::trap_label(code).expect("bounded trap reason");
        let line = format!("MN-LANG-TRAP {nonce:016x} {label}\n");
        let len = line.len() as i64;
        let id = static_bytes(
            &mut om,
            &format!("mn_lang_trap_line_{code}"),
            line.as_bytes(),
        )?;
        lines.push((code, id, len));
    }
    let backend = |e: cranelift_module::ModuleError| MnError::Backend(format!("{e:?}"));
    {
        let mut ctx = om.make_context();
        ctx.func.signature = trap_sig.clone();
        {
            let mut fbc = FunctionBuilderContext::new();
            let mut fb = FunctionBuilder::new(&mut ctx.func, &mut fbc);
            let entry = fb.create_block();
            fb.append_block_params_for_function_params(entry);
            fb.switch_to_block(entry);
            let reason = fb.block_params(entry)[0];
            let sc3_ref = om.declare_func_in_func(sc3, fb.func);
            let exit_ref = om.declare_func_in_func(exit, fb.func);
            for (code, data_id, len) in lines {
                let hit = fb.create_block();
                let after = fb.create_block();
                let cond = fb.ins().icmp_imm(IntCC::Equal, reason, code as i64);
                fb.ins().brif(cond, hit, &[], after, &[]);
                fb.switch_to_block(hit);
                let gv = om.declare_data_in_func(data_id, fb.func);
                let ptr = fb.ins().symbol_value(T_I64, gv);
                let nr = fb
                    .ins()
                    .iconst(T_I64, target.linux_syscalls().unwrap().write as i64);
                let fd = fb.ins().iconst(T_I64, 2);
                let lenv = fb.ins().iconst(T_I64, len);
                fb.ins().call(sc3_ref, &[nr, fd, ptr, lenv]);
                let code70 = fb.ins().iconst(T_I32, crate::config::TRAP_EXIT_CODE as i64);
                fb.ins().call(exit_ref, &[code70]);
                fb.ins()
                    .trap(TrapCode::user(1).expect("valid user trap code"));
                fb.switch_to_block(after);
            }
            let code70 = fb.ins().iconst(T_I32, crate::config::TRAP_EXIT_CODE as i64);
            fb.ins().call(exit_ref, &[code70]);
            fb.ins()
                .trap(TrapCode::user(1).expect("valid user trap code"));
            fb.seal_all_blocks();
            fb.finalize();
        }
        emit::prepare_elf_data(target, &mut ctx);
        om.define_function(trap, &mut ctx).map_err(backend)?;
    }
    let product = om.finish();
    let bytes = product
        .emit()
        .map_err(|e| MnError::Backend(format!("emit lang trap shim elf: {e}")))?;
    if bytes.len() > MAX_COFF_BYTES {
        return Err(MnError::Resource(
            "coff-size",
            "language-trap elf shim object above the frozen cap".into(),
        ));
    }
    Ok(bytes)
}
