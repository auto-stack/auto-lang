//! PLAN-1481 V-03. Explicit Spark measurement, never run by a daily test.
//! gen1-project-cycle <new absolute output directory> <events|native>
//! One invocation is one ordered cohort. The outer driver times the whole
//! process tree and decides which cohorts to repeat. All times are elapsed ns.

use serde_json::{json, Value};
use std::{env, fs, path::PathBuf, time::Instant};

#[path = "gen1-project-cycle/events.rs"]
mod events;
#[cfg(all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"))]
#[path = "gen1-project-cycle/native.rs"]
mod native;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Sources<'a> = &'a [(&'a str, &'a str)];

fn inventory(sources: Sources<'_>) -> Value {
    Value::Array(sources.iter().map(|(name, src)| {
        json!({"name":name, "bytes":src.len(), "blake3":blake3::hash(src.as_bytes()).to_string()})
    }).collect())
}

fn elapsed(start: Instant) -> u64 {
    start.elapsed().as_nanos().try_into().expect("elapsed ns")
}

fn main() -> Result<()> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let [out, lane] = args.as_slice() else {
        return Err("usage: gen1-project-cycle <new absolute directory> <events|native>".into());
    };
    let root = PathBuf::from(out);
    let lane = lane.to_str().ok_or("invalid lane")?;
    if !root.is_absolute() || !matches!(lane, "events" | "native") {
        return Err("expected an absolute output directory and events or native".into());
    }
    if !cfg!(all(
        target_os = "linux",
        target_arch = "aarch64",
        target_env = "gnu"
    )) {
        return Err("requires Spark Linux GNU AArch64".into());
    }
    fs::create_dir(&root)?;
    // Single-threaded startup, before launching any tool. run_events_project
    // creates a fresh subdirectory here even for identical inventories.
    env::set_var("AUTO_PLAN_ARTIFACTS", &root);
    let mut result = match lane {
        "events" => events::run()?,
        #[cfg(all(target_os = "linux", target_arch = "aarch64", target_env = "gnu"))]
        "native" => native::run(&root)?,
        _ => unreachable!(),
    };
    result["schema"] = json!("gen1-project-cycle/1");
    result["lane"] = json!(lane);
    result["project_cache"] = Value::Null;
    result["cache_scope"] = json!("fresh project per request, no persistent project cache or cache repair; recovery exercises only the published artifact");
    println!("{result}");
    Ok(())
}
