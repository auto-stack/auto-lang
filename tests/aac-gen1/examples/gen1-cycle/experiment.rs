//! Internal commands of the Spark measurement driver, never prepare-gen1 options.
use ace_aac_gen1_conformance as gen1;
use serde_json::json;
use std::{
    env,
    path::{Path, PathBuf},
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub fn prepare(args: &[String]) -> Result<()> {
    let [opt, algorithm, action, cache, out] = args else {
        return Err("expected OPT REGALLOC <normal|cold|mismatch|mismatch-first> CACHE OUT".into());
    };
    let mismatch = match action.as_str() {
        "normal" | "cold" => None,
        "mismatch" => Some(1),
        "mismatch-first" => Some(0),
        _ => return Err("unknown build action".into()),
    };
    let options = gen1::PrepareOptions {
        output_dir: PathBuf::from(out),
        cache_dir: mismatch.is_none().then(|| PathBuf::from(cache)),
        mode: Some(gen1::Gen1Mode::Debug),
        cold: action != "normal",
        incremental_env: None,
    };
    let runtime = PathBuf::from(env::var_os("ACE_AAC_COLLECTIONS_LIB").ok_or("no runtime")?);
    let (r, pin) = gen1::prepare_experiment(&options, &runtime, opt, algorithm, mismatch)?;
    println!(
        "{}",
        json!({"pin":pin,"key":r.key,"hit":r.cache_hit,"fingerprint":gen1::compile_fingerprint().to_hex().as_str()})
    );
    Ok(())
}

// Reopen one test path in-process. The caller passes pins from preparation.
pub fn reopen(args: &[String]) -> Result<()> {
    let [root, a, ap, b, bp] = args else {
        return Err("expected PATH A PIN_A B PIN_B".into());
    };
    let root = Path::new(root);
    if root.exists() || !root.is_absolute() {
        return Err("expected fresh absolute path".into());
    }
    env::set_var("AAC1053_GEN1_DIR", root);
    env::set_var("ACE_GEN1_MODE", "debug");
    for (source, pin, accept) in [
        (a, ap, true),
        (b, ap, false),
        (b, bp, true),
        (a, bp, false),
        (a, ap, true),
    ] {
        std::fs::rename(source, root)?;
        let result = (|| -> Result<()> {
            env::set_var(gen1::native_identity::PIN_ENV, pin);
            let check = |yes: bool| -> Result<()> {
                let full = gen1::prepared_compile();
                let worker = gen1::prepared_worker();
                let events = ace_aac_syntax_conformance::m4_checked_events::compile_entry();
                if [full.is_ok(), worker.is_ok(), events.is_ok()] != [yes; 3] {
                    return Err(format!(
                        "admission expected={yes} got {full:?} {worker:?} {events:?}"
                    )
                    .into());
                }
                Ok(())
            };
            check(accept)?;
            if accept {
                let path = root.join(gen1::COMPILE_MANIFEST);
                let good = std::fs::read(&path)?;
                let mut bad = good.clone();
                bad.extend_from_slice(b"mode=debug\n");
                std::fs::write(&path, bad)?;
                let refused = check(false);
                std::fs::write(&path, good)?;
                refused?;
                check(true)?;
            }
            Ok(())
        })();
        std::fs::rename(root, source)?;
        result?;
    }
    println!("reopened with independent compiler, worker and event admission");
    Ok(())
}
