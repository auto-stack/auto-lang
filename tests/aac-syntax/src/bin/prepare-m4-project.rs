//! PLAN-1428: prepare and run the native ARM64 driver for the generated
//! project path (catalog, two-file compile and size/UTF-8 boundaries).
//!
//! Usage: `prepare-m4-project <new-absolute-output-dir>`
//!
//! Builds the closure ONLY from the pinned generated `aac` bundle (five
//! modules + generated adapter + semantic tree) plus the lane-neutral
//! catalog/position modules and `m4_project_driver.at`, through the native
//! A2R + rustc lane. Writes the generated sources, the executable and a
//! manifest, then runs the V-03 size matrix and writes `summary.json`.

use ace_aac_syntax_conformance::m4_profiles::{assemble_profile_files, fixture_profile_files};
use ace_aac_syntax_conformance::{BUDGET, PAGED_FILE_SOURCE};
use ace_core::source::adapter::RUNTIME_TEXT_CAPABILITY;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

const SOURCE_CATALOG: &str = include_str!("../../../../aac/source/source_catalog.at");
const SOURCE_POSITION: &str = include_str!("../../../../aac/source/source_position.at");
const PROJECT_DRIVER: &str = include_str!("../../m4_project_driver.at");

fn generated_modules() -> Result<Vec<(String, String)>, String> {
    let files = fixture_profile_files("aac").map_err(|e| format!("aac fixture: {e}"))?;
    let (_bundle, closure) = assemble_profile_files("aac", &files).map_err(|e| format!("aac assemble: {e}"))?;
    let mut mods = closure;
    mods.push(("paged_file.at".into(), PAGED_FILE_SOURCE.to_string()));
    mods.push(("source_catalog.at".into(), SOURCE_CATALOG.to_string()));
    mods.push(("source_position.at".into(), SOURCE_POSITION.to_string()));
    mods.push(("main.at".into(), PROJECT_DRIVER.to_string()));
    Ok(mods)
}

fn build_driver(root: &Path) -> Result<PathBuf, String> {
    let mods = generated_modules()?;
    let (raw_std, needs_in) = ace_source_query::modules::packages::assemble_auto_package_stdlib_inputs(&mods);
    let mut by_id: std::collections::BTreeMap<String, PackageModuleInput> = std::collections::BTreeMap::new();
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
    for (_, src) in &mods {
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
    for (name, source) in &mods {
        inputs.push(PackageModuleInput {
            package: "app".into(),
            version: "0.1.0".into(),
            id: name.strip_suffix(".at").unwrap_or(name).to_string(),
            source: source.clone(),
            provider: None,
        });
    }
    let mut caps = vec![PACKAGES_CAPABILITY.to_string(), RUNTIME_TEXT_CAPABILITY.to_string()];
    if needs_in {
        caps.push(ace_core::source::packages::IN_CAPABILITY.to_string());
    }
    let product = ace_source_query::modules::packages::compile_package_product_auto(
        &inputs,
        "app::main",
        &caps,
        BUDGET,
    )
    .map_err(|ds| {
        format!(
            "compile product: {} {} {}",
            ds[0].module, ds[0].diagnostic.code, ds[0].diagnostic.message
        )
    })?;
    let store = root.join("store");
    let target = ace_a2x_store::modules::packages::PackageA2xTarget::cold_aggregates(
        &store,
        "m4-1428",
        "app",
        64 << 20,
        ace_a2x_rust::RustTargetProvider::v1(),
        &product,
    )
    .map_err(|e| format!("a2r target: {e:?}"))?;
    let gen = root.join("generated");
    std::fs::create_dir_all(&gen).map_err(|e| e.to_string())?;
    for (path, src) in &target.current.files {
        std::fs::write(gen.join(path), src).map_err(|e| e.to_string())?;
    }
    let exe = root.join("aac1428-project-driver");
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
        .current_dir(&gen)
        .output()
        .map_err(|e| e.to_string())?;
    std::fs::write(root.join("rustc.log"), &out.stderr).map_err(|e| e.to_string())?;
    if !out.status.success() {
        return Err("driver rustc failed".into());
    }
    Ok(exe)
}

fn big_program(bytes: usize, tail_non_ascii: bool) -> String {
    let head = "fn main() int { return 1 }\n";
    let tail_bytes = if tail_non_ascii { 3 } else { 0 };
    let filler = bytes - head.len() - 2 - tail_bytes;
    let cjk = if tail_non_ascii { "中" } else { "" };
    let s = format!("{head}//{}{cjk}", "a".repeat(filler));
    assert_eq!(s.len(), bytes);
    s
}

fn run_driver(exe: &Path, dir: &Path, mode: &str, file: &Path, name: &str, inv: &str) -> Result<(String, f64), String> {
    let out = dir.join(format!("out-{mode}-{name}.txt"));
    let proj_dir = file.parent().unwrap_or(dir);
    let started = Instant::now();
    let status = Command::new(exe)
        .env("A2X_RT_BUDGET", "536870912")
        .env("AAC1428_MODE", mode)
        .env("AAC1428_FILE", file)
        .env("AAC1428_NAME", name)
        .env("AAC1428_DIR", proj_dir)
        .env("AAC1428_INVENTORY", inv)
        .env("AAC1428_OUT", &out)
        .status()
        .map_err(|e| e.to_string())?;
    let elapsed = started.elapsed().as_secs_f64();
    if status.code() != Some(0) {
        return Err(format!("driver exit {status:?} for {mode} {name}"));
    }
    let text = std::fs::read_to_string(&out).map_err(|e| e.to_string())?;
    Ok((text, elapsed))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args_os().skip(1);
    let root = PathBuf::from(args.next().ok_or("pass a new absolute output dir")?);
    if !root.is_absolute() || args.next().is_some() {
        return Err("expected one absolute output directory".into());
    }
    std::fs::create_dir_all(&root)?;
    let t_build = Instant::now();
    let exe = build_driver(&root)?;
    let build_s = t_build.elapsed().as_secs_f64();

    let mut rows = Vec::new();
    let samples_dir = root.join("samples");
    std::fs::create_dir_all(&samples_dir)?;
    for (size, kind) in [(59999usize, "valid"), (60000, "valid"), (60001, "valid"), (204800, "valid"), (524288, "valid")] {
        let sub = samples_dir.join(format!("s{size}"));
        std::fs::create_dir_all(&sub)?;
        let file = sub.join("entry.at");
        let src = big_program(size, false);
        std::fs::write(&file, &src)?;
        let (parsed, t_parse) = run_driver(&exe, &root, "parse", &file, "entry.at", "entry.at")?;
        let (pos, t_pos) = run_driver(&exe, &root, "position", &file, "entry.at", "entry.at")?;
        let ok = parsed.starts_with("PARSE rows=")
            && parsed.contains(&format!("bytes={size}"))
            && parsed.contains(" 0 entry.at 3..7");
        rows.push(format!(
            "{{\"kind\":\"{kind}\",\"bytes\":{size},\"parse_ok\":{ok},\"parse_s\":{t_parse:.4},\"position_s\":{t_pos:.4},\"parse\":{parsed:?},\"position\":{pos:?}}}"
        ));
        if !ok {
            return Err(format!("parse failed for {size}: {parsed}").into());
        }
    }
    // 524289 -> RESOURCE
    {
        let sub = samples_dir.join("s524289");
        std::fs::create_dir_all(&sub)?;
        let file = sub.join("entry.at");
        std::fs::write(&file, big_program(524289, false))?;
        let (out, t) = run_driver(&exe, &root, "catalog", &file, "entry.at", "entry.at")?;
        let ok = out.trim() == "MODULE_ERR RESOURCE entry.at";
        rows.push(format!(
            "{{\"kind\":\"over512k\",\"bytes\":524289,\"rejected\":{ok},\"s\":{t:.4},\"out\":{out:?}}}"
        ));
        if !ok {
            return Err(format!("over-512k sample not rejected as RESOURCE: {out}").into());
        }
    }
    // page-edge bad UTF-8 -> UTF8
    {
        let sub = samples_dir.join("badutf8");
        std::fs::create_dir_all(&sub)?;
        let file = sub.join("entry.at");
        let mut raw = big_program(32767, false).into_bytes();
        raw.push(0xff);
        std::fs::write(&file, &raw)?;
        let (out, t) = run_driver(&exe, &root, "catalog", &file, "entry.at", "entry.at")?;
        let ok = out.trim() == "MODULE_ERR UTF8 entry.at";
        rows.push(format!(
            "{{\"kind\":\"bad_utf8_page_edge\",\"bytes\":32768,\"rejected\":{ok},\"s\":{t:.4},\"out\":{out:?}}}"
        ));
        if !ok {
            return Err(format!("page-edge bad UTF-8 not rejected: {out}").into());
        }
    }
    // exact EOF chunk decode 32768 / 65536 with CJK at EOF + cross-page parse
    for size in [32768usize, 65536] {
        let sub = samples_dir.join(format!("d{size}"));
        std::fs::create_dir_all(&sub)?;
        let file = sub.join("entry.at");
        let src = big_program(size, true);
        std::fs::write(&file, &src)?;
        let (decode, t_dec) = run_driver(&exe, &root, "decode", &file, "entry.at", "entry.at")?;
        let (parsed, t_parse) = run_driver(&exe, &root, "parse", &file, "entry.at", "entry.at")?;
        let ok = decode.starts_with(&format!("DECODE bytes={size} "))
            && decode.contains(&format!("chars={}", size - 2))
            && decode.contains("tail=20013")
            && parsed.contains(&format!("bytes={size}"));
        rows.push(format!(
            "{{\"kind\":\"eof_chunk\",\"bytes\":{size},\"ok\":{ok},\"decode_s\":{t_dec:.4},\"parse_s\":{t_parse:.4},\"decode\":{decode:?},\"parse\":{parsed:?}}}"
        ));
        if !ok {
            return Err(format!("eof chunk sample {size} failed: decode={decode} parse={parsed}").into());
        }
    }

    // >64 KiB module containing a real f-string: the generated bundle at
    // auto-parser@288c0bc still has the 65,536 flat cap, so record the
    // actual outcome (T-03 re-runs this after Parser-021 T-04b).
    {
        let sub = samples_dir.join("fstr66000");
        std::fs::create_dir_all(&sub)?;
        let file = sub.join("entry.at");
        let mut s = String::from("// ");
        s.push_str(&"x".repeat(65950));
        s.push_str("\nfn main() int {\n    let name = \"hi\"\n    let s = f\"前缀${name}后缀\"\n    return 1\n}\n");
        assert!(s.len() > 65536);
        std::fs::write(&file, &s)?;
        let (out, t) = run_driver(&exe, &root, "fstr", &file, "entry.at", "entry.at")?;
        rows.push(format!(
            "{{\"kind\":\"fstr_over_64k\",\"bytes\":{},\"s\":{t:.4},\"out\":{out:?}}}",
            s.len()
        ));
    }
    {
        let sub = samples_dir.join("fstr190");
        std::fs::create_dir_all(&sub)?;
        let file = sub.join("entry.at");
        let s = "fn main() int {\n    let name = \"hi\"\n    let s = f\"中文😀${name}尾\"\n    return 1\n}\n";
        std::fs::write(&file, s)?;
        let (out, t) = run_driver(&exe, &root, "fstr", &file, "entry.at", "entry.at")?;
        rows.push(format!(
            "{{\"kind\":\"fstr_small\",\"bytes\":{},\"s\":{t:.4},\"out\":{out:?}}}",
            s.len()
        ));
    }

    let exe_bytes = std::fs::read(&exe)?;
    let summary = format!(
        "{{\"schema\":\"plan-1428-native/1\",\"driver_blake3\":\"{}\",\"build_s\":{build_s:.4},\"samples\":[{}]}}",
        blake3::hash(&exe_bytes),
        rows.join(",")
    );
    std::fs::write(root.join("summary.json"), &summary)?;
    println!("{summary}");
    Ok(())
}
