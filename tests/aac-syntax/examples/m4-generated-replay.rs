//! PLAN-1452: prepare the generated-frontend / handwritten-frontend replay
//! bundles consumed by `m4::consumer_replay` tests.
//!
//! Usage:
//!   m4-generated-replay prepare-generated <config> <new-absolute-dir>
//!   m4-generated-replay prepare-handwritten <profile> <new-absolute-dir>
//!
//! Each command compiles the Auto closure ONCE, lowers to ABC units and writes
//! `units.bin`, `MANIFEST`, `IDENTITY` to a new directory. Daily tests only
//! load and run these units; they never compile an Auto closure.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use ace_aac_syntax_conformance::m4_generated_replay::{
    closure_identity, generated_closure_sources, generated_observer_sources,
    handwritten_closure_sources,
};
use ace_aac_syntax_conformance::BUDGET;
use ace_core::source::adapter::RUNTIME_TEXT_CAPABILITY;
use ace_core::source::packages::{
    AssemblyBackend, PackageAssemblyContext, PackageModuleInput, ProviderChoice, TargetOs,
    PACKAGES_CAPABILITY,
};
use ace_source_query::modules::packages::assemble_auto_package_stdlib_inputs;

fn std_refs(src: &str, out: &mut Vec<String>) {
    for line in src.lines() {
        if let Some(rest) = line.trim().strip_prefix("use std.") {
            if let Some(id) = rest.split('.').next() {
                let id = id.trim();
                if !id.is_empty() {
                    out.push(id.to_string());
                }
            }
        }
    }
}

fn retain_reachable_std_inputs(
    std_inputs: Vec<PackageModuleInput>,
    app_files: &[(String, String)],
) -> Vec<PackageModuleInput> {
    let mut by_id: std::collections::BTreeMap<String, PackageModuleInput> =
        std::collections::BTreeMap::new();
    for inp in std_inputs {
        by_id.insert(inp.id.clone(), inp);
    }
    let mut queue = Vec::new();
    for (_, src) in app_files {
        std_refs(src, &mut queue);
    }
    let mut keep: BTreeSet<String> = BTreeSet::new();
    while let Some(id) = queue.pop() {
        if !keep.insert(id.clone()) {
            continue;
        }
        if let Some(inp) = by_id.get(&id) {
            let mut refs = Vec::new();
            std_refs(&inp.source, &mut refs);
            queue.extend(refs);
        }
    }
    by_id
        .into_values()
        .filter(|inp| keep.contains(&inp.id))
        .collect()
}

fn retain_entry_closure(mir: &mut ace_av_core::mir::MirModule) -> Result<(), String> {
    use ace_av_core::mir::{CalleeRef, MirInstr};
    let mut retained = vec![false; mir.funcs.len()];
    let mut pending = mir.init.clone();
    pending.push(mir.entry);
    while let Some(index) = pending.pop() {
        let selected = retained.get_mut(index as usize).ok_or("function index")?;
        if *selected {
            continue;
        }
        *selected = true;
        pending.extend(
            mir.funcs[index as usize]
                .blocks
                .iter()
                .flat_map(|b| &b.instrs)
                .filter_map(|i| match i {
                    MirInstr::Call {
                        callee: CalleeRef::Func(t),
                        ..
                    }
                    | MirInstr::CreateClosure {
                        callee: CalleeRef::Func(t),
                        ..
                    } => Some(*t),
                    _ => None,
                }),
        );
    }
    let mut next = 0u32;
    let mapping: Vec<Option<u32>> = retained
        .iter()
        .map(|&keep| {
            keep.then(|| {
                let index = next;
                next += 1;
                Some(index)
            })
            .flatten()
        })
        .collect();
    let mut it = retained.into_iter();
    mir.funcs.retain(|_| it.next().unwrap_or(false));
    let remap = |i: &mut u32| -> Result<(), String> {
        *i = mapping
            .get(*i as usize)
            .copied()
            .flatten()
            .ok_or("callee outside closure")?;
        Ok(())
    };
    remap(&mut mir.entry)?;
    for i in &mut mir.init {
        remap(i)?;
    }
    for ins in mir
        .funcs
        .iter_mut()
        .flat_map(|f| &mut f.blocks)
        .flat_map(|b| &mut b.instrs)
    {
        if let MirInstr::Call {
            callee: CalleeRef::Func(t),
            ..
        } = ins
        {
            remap(t)?;
        }
    }
    Ok(())
}

fn publish(
    kind: &str,
    config: &str,
    mods: &[(String, String)],
    out: &Path,
) -> Result<String, String> {
    if !out.is_absolute() {
        return Err("output directory must be absolute".into());
    }
    if out.exists() {
        return Err(format!(
            "output directory already exists: {}",
            out.display()
        ));
    }
    let closure = closure_identity(mods);
    let (raw_std, needs_in) = assemble_auto_package_stdlib_inputs(mods);
    let mut inputs = retain_reachable_std_inputs(raw_std, mods);
    for (name, source) in mods {
        inputs.push(PackageModuleInput {
            package: "app".to_string(),
            version: "0.1.0".to_string(),
            id: name.strip_suffix(".at").unwrap_or(name).to_string(),
            source: source.clone(),
            provider: None,
        });
    }
    let mut caps = vec![
        PACKAGES_CAPABILITY.to_string(),
        RUNTIME_TEXT_CAPABILITY.to_string(),
    ];
    if needs_in {
        caps.push(ace_core::source::packages::IN_CAPABILITY.to_string());
    }
    let ctx =
        PackageAssemblyContext::new(AssemblyBackend::Av, ProviderChoice::Auto, TargetOs::Linux);
    let product =
        ace_source_query::modules::packages::compile_package_product_auto_prepared_with_context(
            &inputs,
            "app::main",
            &caps,
            BUDGET,
            Some(&ctx),
            |_| Ok(()),
        )
        .map_err(|ds| {
            format!(
                "compile {kind} {config}: {} {} {} @{}..{}",
                ds[0].module,
                ds[0].diagnostic.code,
                ds[0].diagnostic.message,
                ds[0].diagnostic.span.start,
                ds[0].diagnostic.span.end
            )
        })?;
    let init_names: Vec<String> = product
        .bound
        .module_init_order
        .iter()
        .filter_map(|k| product.bound.module_init_fns.get(k).cloned())
        .collect();
    let mut mir = ace_lowering::lower_checked_ac_auto_package_with_init(
        &product.compiled.checked,
        "d_main",
        1,
        &init_names,
    )
    .map_err(|e| format!("lower {kind} {config}: {e:?}"))?;
    if !mir
        .capabilities
        .iter()
        .any(|c| c == RUNTIME_TEXT_CAPABILITY)
    {
        mir.capabilities.push(RUNTIME_TEXT_CAPABILITY.to_string());
    }
    retain_entry_closure(&mut mir)?;
    let units = ace_av::cache::split_units(&mir).map_err(|e| format!("split: {e}"))?;
    let mut bin = Vec::new();
    let mut table = String::new();
    for unit in units.iter() {
        let verified = ace_av_core::verify_mir(unit).map_err(|e| {
            let fn_name = unit
                .funcs
                .first()
                .map(|f| f.name.clone())
                .unwrap_or_default();
            format!(
                "verify_mir owner={} functions={} first={fn_name}: {e:?}",
                unit.owner.module,
                unit.funcs.len()
            )
        })?;
        let abc =
            ace_av_core::encode_abc(verified.module()).map_err(|e| format!("encode_abc: {e:?}"))?;
        let bytes = abc.to_flat();
        let owner = &verified.module().owner;
        table.push_str(&format!(
            "unit\t{}\t{}\t{}\t{}\n",
            bin.len(),
            bytes.len(),
            owner.schema,
            owner.module
        ));
        bin.extend_from_slice(&bytes);
    }
    let mut manifest = String::from("m4-1452-replay-frontend/1\n");
    manifest.push_str(&format!("kind\t{kind}\n"));
    manifest.push_str(&format!("config\t{config}\n"));
    manifest.push_str(&format!("closure\t{closure}\n"));
    manifest.push_str("entry\td_main\n");
    manifest.push_str(&format!(
        "bin\t{}\t{}\n",
        bin.len(),
        blake3::hash(&bin).to_hex()
    ));
    manifest.push_str(&table);
    let identity = blake3::hash(format!("m4-1452-frontend/1|{manifest}").as_bytes())
        .to_hex()
        .to_string();
    std::fs::create_dir(out).map_err(|e| format!("create {}: {e}", out.display()))?;
    std::fs::write(out.join("units.bin"), &bin).map_err(|e| e.to_string())?;
    std::fs::write(out.join("MANIFEST"), &manifest).map_err(|e| e.to_string())?;
    std::fs::write(out.join("IDENTITY"), format!("{identity}\n")).map_err(|e| e.to_string())?;
    Ok(identity)
}

fn publish_native(
    kind: &str,
    config: &str,
    mods: &[(String, String)],
    out: &Path,
) -> Result<String, String> {
    if !out.is_absolute() {
        return Err("output directory must be absolute".into());
    }
    if out.exists() {
        return Err(format!(
            "output directory already exists: {}",
            out.display()
        ));
    }
    let closure = closure_identity(mods);
    let tag = format!("m4-1452-{kind}-{config}");
    let program = ace_aac_syntax_conformance::m4_native::native_program(&tag, mods)?;
    let bytes = std::fs::read(&program.exe)
        .map_err(|e| format!("read prepared native driver {}: {e}", program.exe.display()))?;
    let digest = blake3::hash(&bytes).to_hex().to_string();
    let mut manifest = String::from("m4-1452-replay-native/1\n");
    manifest.push_str(&format!("kind\t{kind}\n"));
    manifest.push_str(&format!("config\t{config}\n"));
    manifest.push_str(&format!("closure\t{closure}\n"));
    manifest.push_str(&format!("driver\t{}\t{digest}\n", bytes.len()));
    let identity = blake3::hash(format!("m4-1452-native/1|{manifest}").as_bytes())
        .to_hex()
        .to_string();
    std::fs::create_dir(out).map_err(|e| format!("create {}: {e}", out.display()))?;
    std::fs::write(out.join("driver"), &bytes).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = std::fs::metadata(out.join("driver"))
            .map_err(|e| e.to_string())?
            .permissions();
        perms.set_mode(0o755);
        std::fs::set_permissions(out.join("driver"), perms).map_err(|e| e.to_string())?;
    }
    std::fs::write(out.join("MANIFEST"), &manifest).map_err(|e| e.to_string())?;
    std::fs::write(out.join("IDENTITY"), format!("{identity}\n")).map_err(|e| e.to_string())?;
    Ok(identity)
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.len() != 3 {
        return Err("usage: m4-generated-replay <prepare-generated|prepare-handwritten> <config> <new-absolute-dir>".into());
    }
    let (kind, config, out) = (args[0].as_str(), args[1].as_str(), PathBuf::from(&args[2]));
    if kind == "prepare-native-generated" || kind == "prepare-native-handwritten" {
        let (nkind, mods) = if kind == "prepare-native-generated" {
            ("observer-generated", generated_observer_sources(config)?)
        } else {
            ("observer-handwritten", handwritten_closure_sources(config)?)
        };
        let identity = publish_native(nkind, config, &mods, &out)?;
        println!(
            "PREPARED {nkind} {config} modules={} dir={} identity={identity}",
            mods.len(),
            out.display()
        );
        return Ok(());
    }
    let (kind, mods) = match kind {
        "prepare-generated" => ("generated", generated_closure_sources(config)?),
        "prepare-handwritten" => ("handwritten", handwritten_closure_sources(config)?),
        other => return Err(format!("unknown command {other}").into()),
    };
    let identity = publish(kind, config, &mods, &out)?;
    println!(
        "PREPARED {kind} {config} modules={} dir={} identity={identity}",
        mods.len(),
        out.display()
    );
    Ok(())
}
