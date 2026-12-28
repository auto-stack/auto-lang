use std::path::Path;
use std::time::{Duration, Instant};

use ace_av_core::contract::{AV_DATA_PROFILE, AV_PROFILE};
use ace_av_core::{abc::DecodedAbc, abc_verify::verify_abc, mir::OwnerScope};
use ace_core::link::CaptureCaps;
use ace_native::emit::{emit_unit_coff_trap_probe, emit_wrapper_coff};
use ace_native::link_driver::{link_only, run_pe, ObjectInput};
use ace_native::typed_entry::{admit_frame_and_exit, trap_label, TypedOutcome};
use serde_json::{json, Value};

const SCALAR_TRAP_LIBRARY: &str = "ace_typed_entry_runtime.lib";
const SCALAR_TRAP_MANIFEST: &str = "scalar-trap.manifest";

/// Bundle the independently built typed-entry runtime at preparation time.
pub fn prepare(root: &Path) -> Result<(), Box<dyn std::error::Error>> {
    let prepared = ace_native::typed_runtime::prepare(None)?;
    let library = std::fs::read(prepared.library)?;
    let actual = blake3::hash(&library).to_hex();
    if actual.as_str() != prepared.identity.content_hash {
        return Err("scalar trap runtime changed during preparation".into());
    }
    std::fs::write(root.join(SCALAR_TRAP_LIBRARY), &library)?;
    std::fs::write(root.join(SCALAR_TRAP_MANIFEST), actual.as_str())?;
    Ok(())
}

/// Whether any function accesses a module cell. The ABC wire carries no cell
/// table (PLAN-960 keeps the cells on the linked program), so a program with
/// cells passes the `globals`/`init` emptiness checks while its instructions
/// still reach for them; the typed-entry probe has no cells to bind
/// (PLAN-1142 T-04: a division by zero in a cell's
/// initializer exits the real PE with the trap code).
pub fn accesses_module_cells(module: &ace_av_core::mir::MirModule) -> bool {
    use ace_av_core::mir::MirInstr;
    module.funcs.iter().any(|function| {
        function
            .blocks
            .iter()
            .flat_map(|block| block.instrs.iter())
            .any(|instruction| {
                matches!(
                    instruction,
                    MirInstr::GlobalGet { .. }
                        | MirInstr::GlobalTake { .. }
                        | MirInstr::GlobalSet { .. }
                )
            })
    })
}

/// The numeric lowering imports fmod/fmodf for precisely these operations.
/// An integer remainder or a float division has no such dependency.
pub fn needs_float_remainder(module: &ace_av_core::mir::MirModule) -> bool {
    use ace_av_core::mir::{BinOp, MirInstr, NumOp};
    module
        .funcs
        .iter()
        .flat_map(|function| &function.blocks)
        .flat_map(|block| &block.instrs)
        .any(|instruction| {
            matches!(
                instruction,
                MirInstr::Bin {
                    op: BinOp::Num { op: NumOp::Rem, ty },
                    ..
                } if ty.is_float()
            )
        })
}

/// The same prepared archive supplies the freestanding math calls and the
/// independent typed trap channel. Never link a second runtime into a probe.
pub fn prepared_runtime(prep: &Path) -> Result<Option<(std::path::PathBuf, blake3::Hash)>, String> {
    let manifest = match std::fs::read_to_string(prep.join(SCALAR_TRAP_MANIFEST)) {
        Ok(manifest) => manifest,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("read scalar trap runtime manifest: {error}")),
    };
    let library = prep.join(SCALAR_TRAP_LIBRARY);
    let digest = read_digest(&library)?;
    if manifest != digest.to_hex().as_str() {
        return Err("scalar trap runtime differs from its preparation digest".into());
    }
    Ok(Some((library, digest)))
}

/// Try the existing pure-scalar trap observer on the very same Gen1 ABC.
/// The ordinary 1051 executable has already run and supplied the guest streams.
pub fn observe(
    prep: &Path,
    decoded: DecodedAbc,
    expected_owner: &OwnerScope,
    work: &Path,
    budget: Duration,
    primary_math_digest: Option<blake3::Hash>,
) -> Result<Option<Value>, String> {
    let started = Instant::now();
    let module = &decoded.module;
    if !matches!(module.profile.as_str(), AV_PROFILE | AV_DATA_PROFILE)
        || !module.capabilities.is_empty()
        || !module.host_imports.is_empty()
        || !module.imports.is_empty()
        || !module.globals.is_empty()
        || !module.init.is_empty()
        || accesses_module_cells(module)
    {
        return Ok(None);
    }
    let Some((library, digest)) = prepared_runtime(prep)? else {
        if primary_math_digest.is_some() {
            return Err("scalar math runtime disappeared before trap observation".into());
        }
        return Ok(None);
    };
    if budget.is_zero() {
        return Err("scalar trap observation has no remaining worker time".into());
    }
    if primary_math_digest.is_some_and(|expected| digest != expected) {
        return Err("scalar math runtime changed before trap observation".into());
    }

    let loaded = verify_abc(decoded, expected_owner).map_err(|error| format!("{error:?}"))?;
    if !loaded.executable() {
        return Err("scalar trap probe requires a verified executable closure".into());
    }
    let module = loaded.module();
    let entry = &module.funcs[module.entry as usize].name;
    let symbol = ace_native::symbols::function_symbol(&module.owner, entry);
    let units = ace_av::cache::split_units(module).map_err(|error| error.to_string())?;
    let mut objects = Vec::with_capacity(units.len());
    for unit in units {
        let object = emit_unit_coff_trap_probe(&unit).map_err(|error| format!("{error:?}"))?;
        objects.push(ObjectInput {
            name: object.symbol,
            bytes: object.bytes,
        });
    }
    let wrapper = emit_wrapper_coff(&symbol).map_err(|error| format!("{error:?}"))?;
    let image = link_only(
        &objects,
        &wrapper,
        ace_native::config::START_SYMBOL,
        work,
        std::slice::from_ref(&library),
        "aac1054-scalar-trap-probe",
    )
    .map_err(|error| format!("{error:?}"))?;
    if read_digest(&library)? != digest {
        return Err("scalar trap runtime changed during linking".into());
    }
    let pe_digest = read_digest(&image.exe_path)?;
    let remaining = budget.saturating_sub(started.elapsed());
    if remaining.is_zero() {
        return Err("scalar trap observation ran out of worker time".into());
    }
    let run = run_pe(
        &image.exe_path,
        remaining,
        CaptureCaps {
            stdout_max: 4096,
            stderr_max: 4096,
        },
    )
    .map_err(|error| format!("{error:?}"))?;
    if read_digest(&image.exe_path)? != pe_digest {
        return Err("scalar trap executable changed during execution".into());
    }
    if !run.stderr.is_empty() {
        return Ok(None);
    }
    let Ok((0, 0, TypedOutcome::Trap { reason })) =
        admit_frame_and_exit(&run.stdout, run.exit_code)
    else {
        return Ok(None);
    };
    let Some(label) = trap_label(reason) else {
        return Ok(None);
    };
    Ok(Some(json!({
        "native_reason": label,
        "executable_blake3": pe_digest.to_hex().as_str(),
        "runtime_blake3": digest.to_hex().as_str(),
        "frame": run.stdout,
    })))
}

fn read_digest(path: &Path) -> Result<blake3::Hash, String> {
    std::fs::read(path)
        .map(|bytes| blake3::hash(&bytes))
        .map_err(|error| format!("read {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::accesses_module_cells;
    use ace_av_core::mir::{MirBlock, MirFunction, MirInstr, MirModule, OwnerScope, Terminator};

    fn module_with(instruction: Option<MirInstr>) -> MirModule {
        let mut module = MirModule::new(OwnerScope {
            schema: "av.mir/1".into(),
            module: "test".into(),
        });
        module.funcs.push(MirFunction {
            owner: module.owner.clone(),
            name: "main".into(),
            sig: 0,
            slots: Vec::new(),
            blocks: vec![MirBlock {
                instrs: instruction.into_iter().collect(),
                term: Terminator::Jump { target: 0 },
            }],
            entry: 0,
            source_snapshot: 0,
            spans: Vec::new(),
            env: None,
        });
        module
    }

    #[test]
    fn only_float_remainders_need_scalar_math_support() {
        use ace_av_core::mir::{BinOp, NumOp, NumTy};

        let needs = |op| {
            super::needs_float_remainder(&module_with(Some(MirInstr::Bin {
                op,
                dst: 0,
                lhs: 1,
                rhs: 2,
            })))
        };
        for ty in [NumTy::F32, NumTy::F64] {
            assert!(needs(BinOp::Num { op: NumOp::Rem, ty }));
            assert!(!needs(BinOp::Num { op: NumOp::Div, ty }));
        }
        for ty in [NumTy::I32, NumTy::U64] {
            assert!(!needs(BinOp::Num { op: NumOp::Rem, ty }));
        }
        assert!(!needs(BinOp::RemI32));
        assert!(!super::needs_float_remainder(&module_with(None)));
    }

    #[test]
    fn a_module_that_reads_or_writes_a_cell_is_not_pure_scalar() {
        assert!(!accesses_module_cells(&module_with(None)));
        assert!(accesses_module_cells(&module_with(Some(
            MirInstr::GlobalGet { dst: 0, global: 0 }
        ))));
        assert!(accesses_module_cells(&module_with(Some(
            MirInstr::GlobalSet {
                dst: 0,
                global: 0,
                src: 1,
            }
        ))));
    }
}
