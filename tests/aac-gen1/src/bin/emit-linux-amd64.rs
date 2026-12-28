//! Explicit SDK preparation. Validate checked ABC from AAC, then produce
//! a freestanding Linux AMD64 binary. Never launch the cross-built image.
use ace_aac_bridge::{NativeRuntime, Outcome};
use ace_av_core::{abc, abc_verify, contract, mir::OwnerScope};
use ace_native::{
    config,
    link_driver::{link_elf, ObjectInput},
    platform_io_linux,
};
use sha2::{Digest, Sha256};
use std::{error::Error, fs, path::PathBuf};

fn main() -> Result<(), Box<dyn Error>> {
    let args = std::env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .collect::<Vec<_>>();
    let [input, work, out] = &args[..] else {
        return Err("usage: emit-linux-amd64 <input.abc> <new-workdir> <new-output.elf>".into());
    };
    if args.iter().any(|p| !p.is_absolute()) || work.exists() || out.exists() {
        return Err("expected absolute paths and new work/output paths".into());
    }
    let abc = fs::read(input)?;
    let decoded = abc::decode_abc(&abc).map_err(|e| format!("ABC decode: {e:?}"))?;
    let schema = match decoded.profile {
        abc::ABC_PROFILE_CORE_I32 => contract::MIR_SCHEMA,
        contract::ABC_PROFILE_DATA => contract::MIR_DATA_SCHEMA,
        _ => return Err("unsupported app profile for standalone AMD64".into()),
    };
    let owner = OwnerScope {
        schema: schema.into(),
        module: "app.main".into(),
    };
    let loaded =
        abc_verify::verify_abc(decoded, &owner).map_err(|e| format!("ABC admission: {e:?}"))?;
    let (objects, payload) = ace_aac_bridge::linux_amd64_objects(&loaded)
        .map_err(|e| format!("AMD64 emission: {e:?}"))?;
    let Outcome::Objects {
        units,
        wrapper,
        runtime: NativeRuntime::None,
        ..
    } = objects
    else {
        return Err("expected standalone native objects".into());
    };
    let mut remaining = payload.as_slice();
    let mut parts = Vec::new();
    for obj in units.into_iter().chain([wrapper]) {
        let (bytes, rest) = remaining
            .split_at_checked(obj.len as usize)
            .ok_or("short object")?;
        if blake3::hash(bytes).as_bytes() != &obj.hash
            || bytes.get(..6) != Some(b"\x7fELF\x02\x01")
            || bytes.get(16..20) != Some(&[1, 0, 62, 0])
        {
            return Err("invalid AMD64 object".into());
        }
        parts.push(ObjectInput {
            name: obj.symbol,
            bytes: bytes.to_vec(),
        });
        remaining = rest;
    }
    if !remaining.is_empty() {
        return Err("unexpected payload tail".into());
    }
    let startup = parts.pop().ok_or("missing wrapper")?;
    let note = format!("abc_sha256={:x}", Sha256::digest(&abc));
    let built = link_elf(
        &parts,
        &startup.bytes,
        config::LINUX_START_TRAMPOLINE,
        work,
        &note,
    )?;
    let bytes = fs::read(built.exe_path)?;
    let report = platform_io_linux::audit_elf_dependencies(&bytes)?;
    if !report.elf64_x86_64_exec
        || report.interpreter.is_some()
        || report.has_dynamic
        || !report.undefined_symbols.is_empty()
    {
        return Err("linked AMD64 ELF is not self-contained".into());
    }
    fs::write(out, &bytes)?;
    println!(
        "{note} elf_sha256={:x} bytes={}",
        Sha256::digest(&bytes),
        bytes.len()
    );
    Ok(())
}
