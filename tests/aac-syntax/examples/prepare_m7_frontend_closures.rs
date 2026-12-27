//! Explicit preparation tool for PLAN-1500 (M7 B1):
//! Pre-builds all native test closures required by `m7_generated_frontend_default.rs`
//! into `<out-dir>` (default `$AUTO_PLAN_ARTIFACTS/m7-closures`) alongside a
//! source/fixture-bound `manifest.json`:
//!   - `profile-aac`
//!   - `profile-age-package`
//!   - `profile-age-component`
//!   - `profile-config-document`
//!   - `profile-age-h0`
//!   - `semantic-default` (the switched default `semantic_modules()` + `SEMANTIC_DRIVER_SOURCE`)
//!
//! Daily tests in `m7_generated_frontend_default.rs` NEVER invoke `rustc` or `cargo`;
//! they validate `manifest.json` against live closure hashes and fail closed if missing or stale.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use ace_a2x_rust::lower_coll::lower_language_program;
use ace_a2x_rust::{assemble_language_file_set, canonical_execution_config, SemanticView};
use ace_aac_syntax_conformance::m4_profiles::{
    assert_strict_handwritten_isolation, closure_modules_sha256, m7_profile_driver_closure,
    m7_semantic_default_closure,
};
use ace_aac_syntax_conformance::BUDGET;
use ace_core::runtime_contract::sha256_hex;
use ace_core::source::adapter::RUNTIME_TEXT_CAPABILITY;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
use ace_source_query::modules::packages::{
    assemble_auto_package_stdlib_inputs, compile_package_product_auto,
};

const M7_PROFILE_CONFIGS: [&str; 5] = [
    "aac",
    "age-package",
    "age-component",
    "config-document",
    "age-h0",
];

fn default_out_dir() -> PathBuf {
    if let Some(p) = std::env::var_os("AUTO_PLAN_ARTIFACTS") {
        return PathBuf::from(p).join("m7-closures");
    }
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/m7-closures")
}

fn parse_out_dir() -> PathBuf {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--out" {
            if i + 1 < args.len() {
                return PathBuf::from(&args[i + 1]);
            }
            eprintln!("error: --out requires a directory path");
            std::process::exit(2);
        }
        if args[i] == "--help" || args[i] == "-h" {
            println!("usage: prepare_m7_frontend_closures [--out <dir>]");
            std::process::exit(0);
        }
        i += 1;
    }
    default_out_dir()
}

fn build_closure_binary(
    name: &str,
    closure: &[(String, String)],
    out_dir: &Path,
    existing_manifest: Option<&serde_json::Value>,
) -> Result<serde_json::Value, String> {
    assert_strict_handwritten_isolation(closure)?;
    let closure_sha = closure_modules_sha256(closure);
    let bin_name = format!("{name}.bin");
    let exe_path = out_dir.join(&bin_name);

    // Reuse existing binary if manifest matches live closure SHA-256 and binary digest.
    if exe_path.is_file() {
        if let Some(m) = existing_manifest {
            if let Some(entry) = m.get("closures").and_then(|c| c.get(name)) {
                let same_closure = entry.get("closure_sha256").and_then(|v| v.as_str())
                    == Some(closure_sha.as_str());
                let want_bin = entry.get("binary_sha256").and_then(|v| v.as_str());
                if same_closure {
                    if let Ok(bytes) = fs::read(&exe_path) {
                        let got_bin = sha256_hex(&bytes);
                        if want_bin == Some(got_bin.as_str()) {
                            eprintln!(
                                "[m7-prep] {name}: up-to-date (closure={})",
                                &closure_sha[..12]
                            );
                            return Ok(entry.clone());
                        }
                    }
                }
            }
        }
    }

    let t0 = Instant::now();
    let work_dir = out_dir.join("work").join(name);
    if work_dir.exists() {
        fs::remove_dir_all(&work_dir)
            .map_err(|e| format!("{name}: clean work dir {}: {e}", work_dir.display()))?;
    }
    let gen_dir = work_dir.join("generated");
    fs::create_dir_all(&gen_dir)
        .map_err(|e| format!("{name}: mkdir {}: {e}", gen_dir.display()))?;

    let (raw_std, needs_in) = assemble_auto_package_stdlib_inputs(closure);
    let mut by_id: BTreeMap<String, PackageModuleInput> = BTreeMap::new();
    for inp in raw_std {
        by_id.insert(inp.id.clone(), inp);
    }
    let collect = |src: &str, out: &mut Vec<String>| {
        for line in src.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("use std.") {
                if let Some(id) = rest.split('.').next() {
                    let id = id.trim();
                    if !id.is_empty() {
                        out.push(id.to_string());
                    }
                }
            }
        }
    };
    let mut queue = Vec::new();
    for (_, src) in closure {
        collect(src, &mut queue);
    }
    let mut keep = std::collections::BTreeSet::new();
    while let Some(id) = queue.pop() {
        if !keep.insert(id.clone()) {
            continue;
        }
        if let Some(inp) = by_id.get(&id) {
            collect(&inp.source, &mut queue);
        }
    }
    let mut inputs: Vec<PackageModuleInput> = by_id
        .into_values()
        .filter(|inp| keep.contains(&inp.id))
        .collect();
    for (mname, source) in closure {
        inputs.push(PackageModuleInput {
            package: "app".into(),
            version: "0.1.0".into(),
            id: mname.strip_suffix(".at").unwrap_or(mname).to_string(),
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
    let product =
        compile_package_product_auto(&inputs, "app::main", &caps, BUDGET).map_err(|ds| {
            format!(
                "{name}: compile closure: {} {} {} @{}..{}",
                ds[0].module,
                ds[0].diagnostic.code,
                ds[0].diagnostic.message,
                ds[0].diagnostic.span.start,
                ds[0].diagnostic.span.end
            )
        })?;
    let view = SemanticView::from_checked(&product.compiled.checked)
        .map_err(|e| format!("{name}: SemanticView: {e:?}"))?;
    let program = lower_language_program(&view, "main")
        .map_err(|e| format!("{name}: A2R lower_language_program: {e:?}"))?;
    let exec_cfg = canonical_execution_config("debug", 67_108_864, None, false, false);
    let fileset = assemble_language_file_set(
        &view,
        &program,
        &product.compiled.input_hash,
        "1500",
        &exec_cfg,
        "main",
    );
    for (rel, body) in &fileset.files {
        fs::write(gen_dir.join(rel), body)
            .map_err(|e| format!("{name}: write generated {rel}: {e}"))?;
    }

    let part_path = out_dir.join(format!("{bin_name}.part"));
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let mut cmd = Command::new(&rustc);
    cmd.args(["--edition", "2021"]);
    // Profile observe binaries are small (~6 MB) and benefit enormously from opt-level=1
    // (<0.5s daily test execution vs ~14s at opt-level=0); the 50+ module semantic compiler
    // builds cleanly at opt-level=0 (~64s) and runs in ~0.3s.
    if name.starts_with("profile-") {
        cmd.args(["-C", "opt-level=1"]);
    }
    if cfg!(windows) {
        cmd.args(["-C", "link-arg=/STACK:16777216"]);
    }
    let out = cmd
        .arg("main.rs")
        .arg("-o")
        .arg(&part_path)
        .current_dir(&gen_dir)
        .output()
        .map_err(|e| format!("{name}: spawn rustc: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "{name}: rustc failed:\n{}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    fs::rename(&part_path, &exe_path)
        .map_err(|e| format!("{name}: publish {}: {e}", exe_path.display()))?;
    let bin_bytes = fs::read(&exe_path).map_err(|e| format!("{name}: read bin: {e}"))?;
    let bin_sha = sha256_hex(&bin_bytes);
    eprintln!(
        "[m7-prep] {name}: built {} bytes in {:.2}s (closure={})",
        bin_bytes.len(),
        t0.elapsed().as_secs_f64(),
        &closure_sha[..12]
    );
    Ok(serde_json::json!({
        "binary": bin_name,
        "closure_sha256": closure_sha,
        "binary_sha256": bin_sha,
        "module_count": closure.len(),
    }))
}

fn run_prepare(out_dir: PathBuf) -> Result<(), String> {
    let total_t0 = Instant::now();
    fs::create_dir_all(&out_dir).map_err(|e| format!("mkdir {}: {e}", out_dir.display()))?;
    let manifest_path = out_dir.join("manifest.json");
    let existing: Option<serde_json::Value> = fs::read_to_string(&manifest_path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok());

    let mut closures_map: BTreeMap<String, serde_json::Value> = existing
        .as_ref()
        .and_then(|m| m.get("closures"))
        .and_then(|c| c.as_object())
        .map(|obj| obj.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
        .unwrap_or_default();

    let flush_manifest = |map: &BTreeMap<String, serde_json::Value>| -> Result<(), String> {
        let manifest = serde_json::json!({
            "schema": "plan1500-m7-closures-v1",
            "closures": map,
        });
        fs::write(
            &manifest_path,
            serde_json::to_string_pretty(&manifest).expect("serialize manifest") + "\n",
        )
        .map_err(|e| format!("write {}: {e}", manifest_path.display()))
    };

    let sem_closure = m7_semantic_default_closure()?;
    let sem_entry = build_closure_binary(
        "semantic-default",
        &sem_closure,
        &out_dir,
        existing.as_ref(),
    )?;
    closures_map.insert("semantic-default".to_string(), sem_entry);
    flush_manifest(&closures_map)?;

    for config in M7_PROFILE_CONFIGS {
        let closure = m7_profile_driver_closure(config)?;
        let key = format!("profile-{config}");
        let entry = build_closure_binary(&key, &closure, &out_dir, existing.as_ref())?;
        closures_map.insert(key, entry);
        flush_manifest(&closures_map)?;
    }

    println!(
        "prepared {} M7 closures in {} ({:.2}s)",
        closures_map.len(),
        out_dir.display(),
        total_t0.elapsed().as_secs_f64()
    );
    Ok(())
}

fn main() {
    let out_dir = parse_out_dir();
    let handle = std::thread::Builder::new()
        .name("prepare-m7-closures".into())
        .stack_size(64 * 1024 * 1024)
        .spawn(move || run_prepare(out_dir))
        .expect("spawn prep thread");
    match handle.join().expect("prep thread panicked") {
        Ok(()) => {}
        Err(e) => {
            eprintln!("ERROR: {e}");
            std::process::exit(1);
        }
    }
}
