//! PLAN-1430: build the checked event driver as a native ACE executable.
//!
//! Usage:
//!   `prepare-m4-checked-events <new-absolute-output-dir>`
//!   `prepare-m4-checked-events warm`   (the `aac1430-driver` tool)
//!
//! The closure (`m4_checked_events::checked_events_modules`) is compiled by
//! the Gen0 frontend, transpiled by A2R and built by rustc. `warm` writes
//! the executable and its manifest beside this binary (the directory the
//! fixed-group runner binds as `AAC1430_NATIVE_DIR`); the explicit form
//! writes them into the given directory together with the generated sources,
//! the rustc log and the build timings.

use ace_aac_syntax_conformance::m4_checked_events::{
    checked_events_manifest, checked_events_modules, CHECKED_EVENTS_DRIVER_EXE,
    CHECKED_EVENTS_MANIFEST,
};
use ace_aac_syntax_conformance::BUDGET;
use ace_core::source::adapter::RUNTIME_TEXT_CAPABILITY;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

fn build_driver(root: &Path) -> Result<(PathBuf, f64, f64, f64), String> {
    let modules = checked_events_modules()?;
    let (raw_std, needs_in) =
        ace_source_query::modules::packages::assemble_auto_package_stdlib_inputs(&modules);
    let mut by_id: std::collections::BTreeMap<String, PackageModuleInput> =
        std::collections::BTreeMap::new();
    for input in raw_std {
        by_id.insert(input.id.clone(), input);
    }
    let collect = |src: &str, out: &mut Vec<String>| {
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
    };
    let mut queue = Vec::new();
    for (_, src) in &modules {
        collect(src, &mut queue);
    }
    let mut keep = std::collections::BTreeSet::new();
    while let Some(id) = queue.pop() {
        if !keep.insert(id.clone()) {
            continue;
        }
        if let Some(input) = by_id.get(&id) {
            collect(&input.source, &mut queue);
        }
    }
    let mut inputs: Vec<PackageModuleInput> = by_id
        .into_values()
        .filter(|input| keep.contains(&input.id))
        .collect();
    for (name, source) in &modules {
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
    let started = Instant::now();
    let product = ace_source_query::modules::packages::compile_package_product_auto(
        &inputs,
        "app::main",
        &caps,
        BUDGET,
    )
    .map_err(|ds| {
        format!(
            "compile product: {} {} {} @{}..{}",
            ds[0].module,
            ds[0].diagnostic.code,
            ds[0].diagnostic.message,
            ds[0].diagnostic.span.start,
            ds[0].diagnostic.span.end
        )
    })?;
    let gen0_s = started.elapsed().as_secs_f64();
    let started = Instant::now();
    // The AACE modules are ordinary-language Auto: the language-channel
    // lowering admits the checked module and emits one self-contained Rust
    // file set with its runtime.
    let view = ace_a2x_rust::SemanticView::from_checked(&product.compiled.checked)
        .map_err(|r| format!("a2r view: {r:?}"))?;
    let program = ace_a2x_rust::lower_coll::lower_language_program(&view, "main")
        .map_err(|r| format!("a2r lower: {r:?}"))?;
    let config = ace_a2x_rust::canonical_execution_config("debug", 16_777_216, None, false, false);
    let set = ace_a2x_rust::assemble_language_file_set(
        &view,
        &program,
        &product.compiled.input_hash,
        "1430",
        &config,
        "main",
    );
    let files: Vec<(String, String)> = set
        .files
        .iter()
        .map(|(path, content)| (path.clone(), content.clone()))
        .collect();
    let a2r_s = started.elapsed().as_secs_f64();
    let generated = root.join("generated");
    std::fs::create_dir_all(&generated).map_err(|e| e.to_string())?;
    std::fs::write(root.join("fileset.manifest"), &set.manifest).map_err(|e| e.to_string())?;
    for (path, src) in &files {
        std::fs::write(generated.join(path), src).map_err(|e| e.to_string())?;
    }
    let exe = root.join(CHECKED_EVENTS_DRIVER_EXE);
    let started = Instant::now();
    let out = Command::new("rustc")
        .args([
            "--edition",
            "2021",
            "-C",
            "opt-level=1",
            "-C",
            "debug-assertions=yes",
            "-C",
            "overflow-checks=yes",
            "main.rs",
            "-o",
        ])
        .arg(&exe)
        .current_dir(&generated)
        .output()
        .map_err(|e| e.to_string())?;
    let rustc_s = started.elapsed().as_secs_f64();
    std::fs::write(root.join("rustc.log"), &out.stderr).map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err("driver rustc failed".into());
    }
    Ok((exe, gen0_s, a2r_s, rustc_s))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let first = args.next().ok_or("pass an output directory or `warm`")?;
    let warm = first == "warm";
    if warm && args.next().is_some() {
        return Err("`warm` takes no other argument".into());
    }
    let root = if warm {
        std::env::current_exe()?
            .parent()
            .ok_or("the prepare binary has no directory")?
            .to_path_buf()
    } else {
        let root = PathBuf::from(first);
        if !root.is_absolute() || args.next().is_some() {
            return Err("expected one absolute output directory, or `warm`".into());
        }
        std::fs::create_dir_all(&root)?;
        root
    };
    let exe = root.join(CHECKED_EVENTS_DRIVER_EXE);
    let manifest = root.join(CHECKED_EVENTS_MANIFEST);
    if let (Ok(bytes), Ok(text)) = (std::fs::read(&exe), std::fs::read_to_string(&manifest)) {
        if checked_events_manifest(&bytes)?.eq(&text) {
            println!("{{\"schema\":\"plan-1430-driver/1\",\"reused\":true}}");
            return Ok(());
        }
    }
    let (exe, gen0_s, a2r_s, rustc_s) = build_driver(&root)?;
    let bytes = std::fs::read(&exe)?;
    std::fs::write(&manifest, checked_events_manifest(&bytes)?)?;
    let summary = format!(
        "{{\"schema\":\"plan-1430-driver/1\",\"gen0_s\":{gen0_s:.4},\"a2r_s\":{a2r_s:.4},\"rustc_s\":{rustc_s:.4},\"exe_bytes\":{},\"exe_blake3\":\"{}\"}}",
        bytes.len(),
        blake3::hash(&bytes)
    );
    if warm {
        println!("{summary}");
    } else {
        std::fs::write(root.join("summary.json"), &summary)?;
        println!("{summary}");
    }
    Ok(())
}
