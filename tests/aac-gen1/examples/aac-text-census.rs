//! PLAN-1540: inspect direct AAC output independently of its text lookup.
//! aac-text-census FILE.abc OWNER [--swap-text FROM TO NEW.abc]
//! FROM and TO are zero-based text ordinals, excluding the scalar prefix.
use ace_av_core::contract::MAX_ABC_INPUT_BYTES;
use ace_av_core::mir::{MirConst, MirInstr, OwnerScope};
use ace_av_core::{LoadedModule, MirModule};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::{Read, Write};

fn admit(bytes: &[u8], owner: &str) -> Result<(LoadedModule, u16), String> {
    let decoded = ace_av_core::decode_abc(bytes).map_err(|e| format!("{e:?}"))?;
    let id = decoded.profile;
    let module = &decoded.module;
    // Reuse the profile -> MIR schema mapping only. AV verifies all declared
    // capabilities and the complete module; no host or foreign grants here.
    let (schema, _) = ace_aac_gen1_conformance::native_bridge_route(
        &module.profile,
        &module.capabilities,
        &module.types,
    )
    .ok_or("unsupported ABC profile")?;
    let expected = OwnerScope {
        schema: schema.into(),
        module: owner.into(),
    };
    let loaded = ace_av_core::verify_abc(decoded, &expected).map_err(|e| format!("{e:?}"))?;
    if !loaded.executable() {
        return Err("expected a complete executable module".into());
    }
    Ok((loaded, id))
}

// AAC emits all scalars before all text rows, preserving duplicate values.
fn text_table(module: &MirModule) -> Result<Vec<&str>, String> {
    let mut texts = Vec::new();
    for constant in &module.consts {
        match constant {
            MirConst::Str(bytes) => {
                texts.push(std::str::from_utf8(bytes).map_err(|e| e.to_string())?)
            }
            _ if !texts.is_empty() => return Err("non-text constant after text table began".into()),
            _ => {}
        }
    }
    Ok(texts)
}

fn census(module: &MirModule, id: u16, bytes: &[u8]) -> Result<Value, String> {
    let texts = text_table(module)?;
    let scalars = module.consts.len() - texts.len();
    let mut functions = Vec::new();
    let mut const_count = 0usize;
    let mut text_refs = 0usize;
    let mut comparisons = 0u64;
    for (index, f) in module.funcs.iter().enumerate() {
        let mut refs = Vec::new();
        let mut instruction = 0usize;
        for (block, b) in f.blocks.iter().enumerate() {
            for (ip, op) in b.instrs.iter().enumerate() {
                let (n, span) = f.spans.get(instruction).ok_or("missing ABC span")?;
                if *n as usize != instruction
                    || span.func as usize != index
                    || span.start > span.end
                {
                    return Err(format!(
                        "invalid span at function {index} instruction {instruction}"
                    ));
                }
                if let MirInstr::Const { dst, value } = op {
                    const_count += 1;
                    if let MirConst::Str(_) = module
                        .consts
                        .get(*value as usize)
                        .ok_or("invalid constant index")?
                    {
                        let ordinal = *value as usize - scalars;
                        // A successful first-match linear scan examines rows 0..=ordinal.
                        comparisons += ordinal as u64 + 1;
                        refs.push(json!({
                            "block": block, "ip": ip, "instruction": instruction,
                            "dst": dst, "constant": value, "ordinal": ordinal,
                            "span": [span.start, span.end],
                        }));
                    }
                }
                instruction += 1;
            }
        }
        if instruction != f.spans.len() {
            return Err(format!("extra spans in function {index}"));
        }
        text_refs += refs.len();
        functions.push(json!({
            "index": index, "name": f.name, "source_snapshot": f.source_snapshot,
            "slots": f.slots.len(), "blocks": f.blocks.len(),
            "instructions": instruction, "refs": refs,
        }));
    }
    let mut report = json!({
        "schema": "aac-text-census/1", "abc_sha256": format!("{:x}", Sha256::digest(bytes)),
        "abc_bytes": bytes.len(), "profile": module.profile, "profile_id": id,
        "owner": module.owner.module, "capabilities": module.capabilities,
        "host_imports": module.host_imports.len(), "entry": module.entry,
        "constants": module.consts.len(), "scalar_count": scalars, "texts": texts,
        "const_count": const_count, "text_refs": text_refs, "linear_comparisons": comparisons,
    });
    report["functions"] = Value::Array(functions);
    Ok(report)
}

// Negative control: change one Const, leaving the table and its order intact.
// The production codec regenerates the checksum; AV must admit the new bytes.
fn swapped(module: &MirModule, from: usize, to: usize) -> Result<Vec<u8>, String> {
    let texts = text_table(module)?;
    if from >= texts.len() || to >= texts.len() || texts[from] == texts[to] {
        return Err("expected two distinct text values in the table".into());
    }
    let scalars = module.consts.len() - texts.len();
    let mut changed = module.clone();
    let reference = changed
        .funcs
        .iter_mut()
        .flat_map(|f| &mut f.blocks)
        .flat_map(|b| &mut b.instrs)
        .find_map(|op| match op {
            MirInstr::Const { value, .. } if *value as usize == scalars + from => Some(value),
            _ => None,
        })
        .ok_or("no Const references the selected text")?;
    *reference = (scalars + to) as u32;
    ace_av_core::encode_abc(&changed)
        .map(|encoded| encoded.to_flat())
        .map_err(|e| format!("{e:?}"))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [path, owner, options @ ..] = args.as_slice() else {
        return Err("expected FILE.abc OWNER [--swap-text FROM TO NEW.abc]".into());
    };
    if owner.is_empty() {
        return Err("expected a non-empty owner".into());
    }
    let mut bytes = Vec::new();
    File::open(path)?
        .take(MAX_ABC_INPUT_BYTES as u64 + 1)
        .read_to_end(&mut bytes)?;
    let (loaded, id) = admit(&bytes, owner)?;
    let report = match options {
        [] => census(loaded.module(), id, &bytes)?,
        [flag, from, to, target] if flag == "--swap-text" => {
            let altered = swapped(loaded.module(), from.parse()?, to.parse()?)?;
            let (checked, profile) = admit(&altered, owner)?;
            let report = census(checked.module(), profile, &altered)?;
            File::create_new(target)?.write_all(&altered)?;
            report
        }
        _ => return Err("expected --swap-text FROM TO NEW.abc".into()),
    };
    serde_json::to_writer(std::io::stdout().lock(), &report)?;
    Ok(())
}
