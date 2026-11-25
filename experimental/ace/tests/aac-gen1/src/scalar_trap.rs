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

/// Try the existing pure-scalar trap observer on the very same Gen1 ABC.
/// The ordinary 1051 executable has already run and supplied the guest streams.
pub fn observe(
    prep: &Path,
    decoded: DecodedAbc,
    expected_owner: &OwnerScope,
    work: &Path,
    budget: Duration,
) -> Result<Option<Value>, String> {
    let started = Instant::now();
    let module = &decoded.module;
    if !matches!(module.profile.as_str(), AV_PROFILE | AV_DATA_PROFILE)
        || !module.capabilities.is_empty()
        || !module.host_imports.is_empty()
        || !module.imports.is_empty()
        || !module.globals.is_empty()
        || !module.init.is_empty()
    {
        return Ok(None);
    }
    let manifest = match std::fs::read_to_string(prep.join(SCALAR_TRAP_MANIFEST)) {
        Ok(manifest) => manifest,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(format!("read scalar trap runtime manifest: {error}")),
    };
    let library = prep.join(SCALAR_TRAP_LIBRARY);
    if budget.is_zero() {
        return Err("scalar trap observation has no remaining worker time".into());
    }
    let digest = read_digest(&library)?;
    if manifest != digest.to_hex().as_str() {
        return Err("scalar trap runtime differs from its preparation digest".into());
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
