//! `abc-av-run <abc> [owner-module]` — read one ABC back independently of the
//! native backend (PLAN-1142 T-03).
//!
//! The module is decoded, admitted by the AV verifier, split into function
//! units, linked and executed by the AV interpreter; the entry's scalar value
//! is printed. Nothing here trusts the native lowering or the PE: the same
//! bytes the bridge consumed are checked and run a second way.
use ace_av_core::mir::OwnerScope;
use ace_av_core::{ExecOutcome, FunctionCode, ProgramSnapshot, Value};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

fn main() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let path = std::path::PathBuf::from(args.next().ok_or("pass the ABC path")?);
    let module_name = args
        .next()
        .map(|v| v.to_string_lossy().into_owned())
        .unwrap_or_else(|| "aac1053.gen1.worker".to_string());
    if args.next().is_some() {
        return Err("expected the ABC path and an optional owner module".into());
    }
    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
    let decoded = ace_av_core::decode_abc(&bytes).map_err(|e| format!("{e:?}"))?;
    let profile = decoded.module.profile.clone();
    let schema = match profile.as_str() {
        ace_av_core::contract::AV_PROFILE => ace_av_core::contract::MIR_SCHEMA,
        ace_av_core::contract::AV_DATA_PROFILE => ace_av_core::contract::MIR_DATA_SCHEMA,
        ace_av_core::contract::AV_OWNED_PROFILE => ace_av_core::contract::MIR_OWNED_SCHEMA,
        ace_av_core::contract::AV_COLLECTIONS_PROFILE => {
            ace_av_core::contract::MIR_COLLECTIONS_SCHEMA
        }
        ace_av_core::contract::AV_CLOSURES_PROFILE => ace_av_core::contract::MIR_CLOSURES_SCHEMA,
        ace_av_core::contract::AV_DYNAMIC_PROFILE => ace_av_core::contract::MIR_DYNAMIC_SCHEMA,
        ace_av_core::contract::AV_ENTRY_UNIT_PROFILE => {
            ace_av_core::contract::MIR_ENTRY_UNIT_SCHEMA
        }
        other => return Err(format!("unknown module profile {other}").into()),
    };
    let loaded = ace_av_core::verify_abc(
        decoded,
        &OwnerScope {
            schema: schema.into(),
            module: module_name,
        },
    )
    .map_err(|e| format!("{e:?}"))?;
    let module = loaded.module();
    let functions = module.funcs.len();
    let blocks = module.funcs.iter().map(|f| f.blocks.len()).sum::<usize>();
    let entry = module.funcs[module.entry as usize].name.clone();
    // `ABC_AV_RUN_DUMP=1` also prints the entry function's MIR (debugging aid).
    if std::env::var_os("ABC_AV_RUN_DUMP").is_some() {
        eprintln!("{:#?}", module.funcs[module.entry as usize]);
        eprintln!("slots {:#?}", &module.funcs[module.entry as usize].slots);
    }
    let units = ace_av::cache::split_units(module).map_err(|e| format!("{e:?}"))?;
    let mut code = Vec::with_capacity(units.len());
    for unit in units {
        let encoded = ace_av_core::encode_abc(&unit).map_err(|e| format!("{e:?}"))?;
        let admitted = ace_av_core::verify_abc_bytes(&encoded.to_flat(), &unit.owner)
            .map_err(|e| format!("{e:?}"))?;
        code.push(Arc::new(FunctionCode::admit_unit(admitted, 1)?));
    }
    let program = ProgramSnapshot::link(code, &entry, 1).map_err(|e| format!("{e:?}"))?;
    let limits = ace_av_core::av::ExecLimits {
        wall: Duration::from_secs(600),
        ..Default::default()
    };
    let started = std::time::Instant::now();
    let (outcome, _, summary) = ace_av_core::av::execute_program_platform(
        &program,
        &limits,
        &Default::default(),
        &[],
        None,
        &mut ace_av_core::platform_io::CapturePlatformIo::default(),
    )
    .map_err(|e| format!("{e:?}"))?;
    let _ = &summary;
    let value = match outcome {
        ExecOutcome::Success { value, .. } => match value {
            Value::I32(v) => v,
            other => return Err(format!("entry returned {other:?}").into()),
        },
        other => return Err(format!("AV outcome: {other:?}").into()),
    };
    let mut facts = BTreeMap::new();
    facts.insert("abc_bytes", bytes.len().to_string());
    facts.insert("functions", functions.to_string());
    facts.insert("blocks", blocks.to_string());
    facts.insert("value", value.to_string());
    facts.insert("secs", format!("{:.3}", started.elapsed().as_secs_f64()));
    println!(
        "{}",
        serde_json::to_string(&facts).map_err(|e| e.to_string())?
    );
    Ok(())
}
