//! PLAN-1520. Read the compiler's original verified ABC. No relowering or emission.
use ace_aac_gen1_conformance as gen1;
use ace_av_core::mir::{CalleeRef, MirFunction, MirInstr, OwnerScope, SlotKind};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, env, fs, path::Path};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn framed(h: &mut blake3::Hasher, bytes: &[u8]) {
    h.update(&(bytes.len() as u64).to_le_bytes());
    h.update(bytes);
}

// Same three domains and byte framing as gen-next::read_project_inputs.
fn check_project(dir: &Path, receipt: &Value) -> Result<()> {
    let mut source = blake3::Hasher::new_derive_key("aac-gen-next project v1");
    let mut stdlib = blake3::Hasher::new_derive_key("aac-gen-next stdlib v1");
    let mut grammar = blake3::Hasher::new_derive_key("aac-gen-next generated-grammar v2");
    let mut generated = BTreeMap::new();
    for name in fs::read_to_string(dir.join("inventory.txt"))?.lines() {
        if !name
            .split('/')
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
        {
            return Err("invalid module path".into());
        }
        let file = format!("{name}.at");
        let bytes = fs::read(dir.join("s-project").join(&file))?;
        let hasher = if name.starts_with("std/") {
            &mut stdlib
        } else {
            &mut source
        };
        framed(hasher, name.as_bytes());
        framed(hasher, &bytes);
        if gen1::certification::FRONTEND_FIVE_MODULES.contains(&file.as_str()) {
            generated.insert(file, bytes);
        }
    }
    if generated.len() != gen1::certification::FRONTEND_FIVE_MODULES.len() {
        return Err("missing generated grammar".into());
    }
    for (name, bytes) in generated {
        framed(&mut grammar, name.as_bytes());
        framed(&mut grammar, &bytes);
    }
    for (key, hash) in [("source", source), ("grammar", grammar), ("stdlib", stdlib)] {
        if receipt[key] != hash.finalize().to_string() {
            return Err(format!("changed project {key}").into());
        }
    }
    Ok(())
}

fn census(f: &MirFunction, index: usize, extra: usize) -> Result<Value> {
    let mut counts = BTreeMap::<String, usize>::new();
    let mut calls = BTreeMap::<u32, usize>::new();
    let mut sites = vec![];
    let mut pairs = vec![];
    let mut adjacent = 0;
    let mut ordinal = 0;
    let mut begin = u32::MAX;
    let mut end = 0;
    for (block, b) in f.blocks.iter().enumerate() {
        // PLAN-1490's necessary condition only. Keep aliases and calls visible;
        // repetition does not by itself prove a legal replacement.
        let mut previous = BTreeMap::new();
        let mut roots = BTreeMap::new();
        for (ip, op) in b.instrs.iter().enumerate() {
            let (n, span) = f.spans.get(ordinal).ok_or("missing ABC span")?;
            if *n as usize != ordinal || span.func as usize != index || span.start > span.end {
                return Err(format!("invalid source span {} {ordinal}", f.name).into());
            }
            ordinal += 1;
            if span.start < span.end {
                begin = begin.min(span.start);
                end = end.max(span.end);
            }
            let label = format!("{op:?}");
            *counts
                .entry(
                    label
                        .split_whitespace()
                        .next()
                        .ok_or("empty opcode")?
                        .to_owned(),
                )
                .or_default() += 1;
            if let Some(dst) = op.def_slot() {
                previous.remove(&dst);
                roots.remove(&dst);
            }
            match op {
                MirInstr::Call {
                    callee: CalleeRef::Func(id),
                    ..
                } => {
                    *calls.entry(*id).or_default() += 1;
                }
                MirInstr::BorrowEnd { token } => {
                    previous.remove(token);
                    roots.remove(token);
                }
                MirInstr::View { dst, src } => {
                    roots.insert(*dst, (*src, ip));
                }
                MirInstr::StrLen { view, dst } => {
                    if let Some((prior, old)) = previous.insert(*view, (ip, *dst)) {
                        pairs.push((block, prior, ip, *view));
                        if prior + 1 == ip && old != *dst {
                            adjacent += 1;
                        }
                    }
                    let release = b.instrs[ip + 1..]
                        .iter()
                        .position(|x| {
                            matches!(x, MirInstr::BorrowEnd { token } if token == view)
                                || x.def_slot() == Some(*view)
                        })
                        .map(|k| k + ip + 1);
                    sites.push(json!({
                        "block":block,"ip":ip,"view":view,"dst":dst,
                        "view_root_ip":roots.get(view),
                        "end_or_rebind_ip":release,
                        "span":[span.start,span.end]
                    }));
                }
                _ => {}
            }
        }
    }
    if ordinal != f.spans.len() {
        return Err("unexpected extra ABC spans".into());
    }
    Ok(json!({
        "name": f.name, "symbol": ace_native::symbols::function_symbol(&f.owner, &f.name),
        "index": index, "range": if end == 0 { None } else { Some([begin,end]) },
        "slots": f.slots.len(), "temps": f.slots.iter().filter(|s| s.kind == SlotKind::Temp).count(),
        "blocks": f.blocks.len(), "instructions":ordinal, "ops":counts, "direct_calls":calls,
        "frame_cells": f.slots.len() + extra, "str_len": sites.len(), "sites":sites,
        "block_same_view":pairs.len(), "adjacent_same_view":adjacent, "pairs":pairs
    }))
}

// The PLAN-1068 T-17 platform witness contains three definitions, only two
// of which belong to the reachable set. Check the admitted AV program and
// run it without the Bridge so the resource and value oracles are independent.
fn verify_project(path: &Path, platform: bool) -> Result<()> {
    use ace_av_core::{ExecOutcome, FunctionCode, ProgramSnapshot};
    use std::sync::Arc;
    let bytes = fs::read(path)?;
    let decoded = ace_av_core::decode_abc(&bytes).map_err(|e| format!("{e:?}"))?;
    let (schema, _) =
        gen1::native_bridge_route_module(&decoded.module).ok_or("unsupported project")?;
    let loaded = ace_av_core::verify_abc(
        decoded,
        &OwnerScope {
            schema: schema.into(),
            module: "app.main".into(),
        },
    )
    .map_err(|e| format!("{e:?}"))?;
    let module = loaded.module();
    let entry = &module.funcs[module.entry as usize].name;
    let mut code = Vec::new();
    for unit in ace_av::cache::split_units(module)? {
        let encoded = ace_av_core::encode_abc(&unit).map_err(|e| format!("{e:?}"))?;
        let admitted = ace_av_core::verify_abc_bytes(&encoded.to_flat(), &unit.owner)
            .map_err(|e| format!("{e:?}"))?;
        code.push(Arc::new(FunctionCode::admit_unit(admitted, 1)?));
    }
    let program = ProgramSnapshot::link(code, entry, 1).map_err(|e| format!("{e:?}"))?;
    let run = |caps: &[String]| {
        ace_av_core::av::execute_program_platform(
            &program,
            &Default::default(),
            &Default::default(),
            caps,
            None,
            &mut ace_av_core::platform_io::LinuxPlatformIo::default(),
        )
    };
    let mut caps = Vec::new();
    if platform {
        if module.funcs.len() != 2
            || module.capabilities != ["platform.mem"]
            || module.host_imports.len() != 4
            || module
                .host_imports
                .iter()
                .any(|i| i.capability != "platform.mem")
            || !matches!(run(&[]), Err(e) if e.code == "host.unauthorized")
        {
            return Err("unexpected reachable closure or authority".into());
        }
        caps.push("platform.mem".into());
    }
    let (outcome, _, summary) = run(&caps).map_err(|e| format!("{e:?}"))?;
    if !matches!(
        outcome,
        ExecOutcome::Success {
            value: ace_av_core::Value::I32(42),
            ..
        }
    ) || summary.leaked_regions_cleaned != 0
        || summary.live_mapped_at_exit != 0
    {
        return Err(format!(
            "expected 42 and no region leaks, got {outcome:?}, leaks={} live={}",
            summary.leaked_regions_cleaned, summary.live_mapped_at_exit
        )
        .into());
    }
    println!(
        "{}",
        json!({"abc": format!("{:x}", Sha256::digest(&bytes)), "functions": module.funcs.len(),
        "imports": module.host_imports.len(), "capabilities": caps, "value": 42})
    );
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if let [flag, path] = args.as_slice() {
        if flag == "--platform" || flag == "--project" {
            return verify_project(Path::new(path), flag == "--platform");
        }
    }
    if args.len() != 1 {
        return Err("expected generation directory, --platform ABC or --project ABC".into());
    }
    let dir = env::args_os()
        .nth(1)
        .ok_or("expected compiler generation directory")?;
    let dir = Path::new(&dir);
    let receipt: Value = serde_json::from_slice(&fs::read(dir.join("experiment.json"))?)?;
    if receipt["schema"] != "aace-native-generation/2" || receipt["image"] != "compiler.elf" {
        return Err("wrong generation".into());
    }
    check_project(dir, &receipt)?;
    let abc = fs::read(dir.join("s.abc"))?;
    if abc.len() > 8 * 1024 * 1024 || receipt["abc_sha256"] != format!("{:x}", Sha256::digest(&abc))
    {
        return Err("wrong ABC".into());
    }
    let decoded = ace_av_core::abc::decode_abc(&abc).map_err(|e| format!("{e:?}"))?;
    let (schema, mode) =
        gen1::native_bridge_route_module(&decoded.module).ok_or("unsupported route")?;
    let mut owner = OwnerScope {
        schema: schema.to_owned(),
        module: decoded.module.owner.module.clone(),
    };
    if owner.module.is_empty() {
        owner.module = "aac1054.gen-next".into();
    }
    let checked = ace_av_core::verify_abc(decoded, &owner).map_err(|e| format!("{e:?}"))?;
    let module = checked.module();
    if !checked.executable()
        || module.is_unit
        || !matches!(
            mode,
            ace_aac_bridge::Mode::NativeCollections | ace_aac_bridge::Mode::NativeHostedCollections
        )
    {
        return Err("expected complete collections closure".into());
    }
    let extra = if ace_native::collections_lower::module_has_error_edges(module) {
        7
    } else {
        2
    };
    let functions = module
        .funcs
        .iter()
        .enumerate()
        .map(|(i, f)| census(f, i, extra))
        .collect::<Result<Vec<_>>>()?;
    let image = fs::read(dir.join("compiler.elf"))?;
    println!(
        "{}",
        json!({
            "profile":module.profile, "entry":module.entry, "mir_heap_estimate":module.heap_estimate(),
            "abc_sha256": receipt["abc_sha256"], "image_blake3": blake3::hash(&image).to_string(),
            "frame_extra":extra, "functions": functions
        })
    );
    Ok(())
}
