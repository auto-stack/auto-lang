//! PLAN-1441: read-only module inputs of an assembled AACE frontend profile.
//!
//! One process handles one or more assembled profile directories and prints one
//! JSON report on stdout. Nothing is compiled or executed; the only write is
//! the optional `--out` file. The report
//! is the input of `scripts/aace-module-dependencies.py`; the pass/fail
//! decision belongs to that script.
//!
//! ```text
//! m5-module-inputs <config>=<absolute-dir> [<config>=<absolute-dir> ...]
//!     [--entry <config>=<absolute .at file> ...] [--out <file>]
//! ```
//!
//! Per directory, in this order:
//!   1. `reopen_assembled_profile` — the existing strict disk validation
//!      (exact nine closure modules + `manifest.json`). A rejected directory is
//!      reported as `assembly.rejected` and nothing further is read from it.
//!   2. `--entry` files — additional `app` package modules bound exactly the
//!      way the M4 reopen tests add their driver (`main.at`). They are NOT part
//!      of the locked closure and never replace a closure module. They model
//!      the callers of the closure (drivers, product entries).
//!   3. the real AV binding (`bind_packages_auto`, same std retention rule as
//!      the reopen tests) — imports per module and actual direct call edges.
//!      The binder verdict is reported, never repaired: a missing import or a
//!      private symbol stays a binder rejection in the report.
//!
//! Exit codes: 0 = report written; 2 = usage error; 3 = an `--entry` file
//! could not be read (no report). A rejected assembly or binder is still 0.

use ace_aac_syntax_conformance::m4_profiles::{reopen_assembled_profile, ASSEMBLED_CLOSURE_FILES};
use ace_aac_syntax_conformance::BUDGET;
use ace_core::runtime_contract::sha256_hex;
use ace_core::source::adapter::RUNTIME_TEXT_CAPABILITY;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

const USAGE: &str =
    "usage: m5-module-inputs <config>=<absolute-dir> [<config>=<absolute-dir> ...] \
                     [--entry <config>=<absolute .at file> ...] [--out <file>]";

/// The entry module the reopen tests add next to the closure.
const SYNTHETIC_ENTRY: &str = "pub fn main() int { return 0 }\n";

struct Request {
    config: String,
    dir: PathBuf,
}

fn split_pair(raw: &str, label: &str, must_be_absolute: bool) -> Result<(String, PathBuf), String> {
    let (key, value) = raw
        .split_once('=')
        .ok_or_else(|| format!("{label} must be <config>=<path>, got `{raw}`; {USAGE}"))?;
    if key.is_empty() || value.is_empty() {
        return Err(format!(
            "{label} must be <config>=<path>, got `{raw}`; {USAGE}"
        ));
    }
    let path = PathBuf::from(value);
    if must_be_absolute && !path.is_absolute() {
        return Err(format!("{label} path must be absolute: {}", path.display()));
    }
    Ok((key.to_string(), path))
}

fn parse_args() -> Result<(Vec<Request>, Vec<(String, PathBuf)>, Option<PathBuf>), String> {
    let mut requests = Vec::new();
    let mut entries = Vec::new();
    let mut out: Option<PathBuf> = None;
    let mut args = std::env::args_os().skip(1);
    while let Some(raw) = args.next() {
        let s = raw
            .into_string()
            .map_err(|_| format!("non-UTF-8 argument; {USAGE}"))?;
        if s == "--out" {
            if out.is_some() {
                return Err(format!("duplicate `--out`; {USAGE}"));
            }
            let value = args
                .next()
                .ok_or_else(|| format!("missing file after `--out`; {USAGE}"))?;
            out = Some(PathBuf::from(value));
        } else if s == "--entry" {
            let value = args
                .next()
                .ok_or_else(|| format!("missing <config>=<file> after `--entry`; {USAGE}"))?;
            let value = value
                .into_string()
                .map_err(|_| format!("non-UTF-8 `--entry` value; {USAGE}"))?;
            entries.push(split_pair(&value, "--entry", true)?);
        } else if s.starts_with('-') {
            return Err(format!("unknown flag `{s}`; {USAGE}"));
        } else {
            let (config, dir) = split_pair(&s, "assembled directory", true)?;
            requests.push(Request { config, dir });
        }
    }
    if requests.is_empty() {
        return Err(format!(
            "expected at least one <config>=<absolute-dir>; {USAGE}"
        ));
    }
    for (index, request) in requests.iter().enumerate() {
        if requests[..index].iter().any(|r| r.config == request.config) {
            return Err(format!(
                "config `{}` is given twice; {USAGE}",
                request.config
            ));
        }
    }
    for (config, _) in &entries {
        if !requests.iter().any(|r| &r.config == config) {
            return Err(format!(
                "`--entry` names config `{config}` which has no assembled directory; {USAGE}"
            ));
        }
    }
    Ok((requests, entries, out))
}

/// Same reachability rule as the M4 reopen tests: a std module is kept when
/// a kept module has a line that starts with `use std.<id>`.
fn retain_reachable_std_inputs(
    std_inputs: Vec<PackageModuleInput>,
    files: &[(String, String)],
) -> Vec<PackageModuleInput> {
    let collect = |src: &str, out: &mut Vec<String>| {
        for line in src.lines() {
            if let Some(rest) = line.trim().strip_prefix("use std.") {
                let id = rest.split('.').next().unwrap_or("").trim();
                if !id.is_empty() {
                    out.push(id.to_string());
                }
            }
        }
    };
    let mut by_id: BTreeMap<String, PackageModuleInput> = BTreeMap::new();
    for input in std_inputs {
        by_id.insert(input.id.clone(), input);
    }
    let mut queue = Vec::new();
    for (_, src) in files {
        collect(src, &mut queue);
    }
    let mut keep = BTreeSet::new();
    while let Some(id) = queue.pop() {
        if !keep.insert(id.clone()) {
            continue;
        }
        if let Some(input) = by_id.get(&id) {
            collect(&input.source, &mut queue);
        }
    }
    by_id
        .into_iter()
        .filter(|(id, _)| keep.contains(id))
        .map(|(_, input)| input)
        .collect()
}

/// Valid module identity, same rule as the core module binder.
fn valid_id(id: &str) -> bool {
    let mut bytes = id.bytes();
    matches!(bytes.next(), Some(b'a'..=b'z' | b'A'..=b'Z' | b'_'))
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

struct EntryModule {
    id: String,
    source: String,
}

fn load_entries(
    entries: &[(String, PathBuf)],
    config: &str,
) -> Result<(Vec<EntryModule>, Vec<Value>), String> {
    let mut loaded: Vec<EntryModule> = Vec::new();
    let mut reported = Vec::new();
    for (entry_config, path) in entries {
        if entry_config != config {
            continue;
        }
        let id = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_string();
        let raw = std::fs::read(path)
            .map_err(|e| format!("--entry file {} cannot be read: {e}", path.display()))?;
        let source = String::from_utf8(raw)
            .map_err(|e| format!("--entry file {} is not UTF-8: {e}", path.display()))?;
        if !valid_id(&id) {
            return Err(format!(
                "--entry file {} has no valid module identity `{id}`",
                path.display()
            ));
        }
        reported.push(json!({
            "id": id,
            "path": path.display().to_string(),
            "bytes": source.len(),
            "sha256": sha256_hex(source.as_bytes()),
        }));
        loaded.push(EntryModule { id, source });
    }
    Ok((loaded, reported))
}

fn module_unit(
    key: &str,
    origin: &str,
    source: &str,
    syntax: &ace_core::source::packages::PackageSyntax,
) -> Value {
    json!({
        "key": key,
        "origin": origin,
        "bytes": source.len(),
        "sha256": sha256_hex(source.as_bytes()),
        "imports": syntax
            .imports
            .iter()
            .map(|i| json!({
                "path": i.path,
                "alias": i.alias,
                "bound_name": i.bound_name(),
                "reexport": i.reexport,
                "span": [i.span.start, i.span.end],
            }))
            .collect::<Vec<_>>(),
        "exports": syntax.exports,
    })
}

fn bind(closure: &[(String, String)], entries: &[EntryModule]) -> Result<Value, String> {
    let mut files: Vec<(String, String)> = closure.to_vec();
    let mut app_sources: Vec<(String, String)> = Vec::new();
    for entry in entries {
        if ASSEMBLED_CLOSURE_FILES.contains(&entry.id.as_str()) {
            // An entry never shadows a locked closure module.
            continue;
        }
        app_sources.push((entry.id.clone(), entry.source.clone()));
        files.push((entry.id.clone() + ".at", entry.source.clone()));
    }
    let mut synthetic = false;
    if !app_sources.iter().any(|(id, _)| id == "main") {
        synthetic = true;
        app_sources.push(("main".to_string(), SYNTHETIC_ENTRY.to_string()));
        files.push(("main.at".to_string(), SYNTHETIC_ENTRY.to_string()));
    }

    let (raw_std_inputs, needs_in) =
        ace_source_query::modules::packages::assemble_auto_package_stdlib_inputs(&files);
    let mut inputs = retain_reachable_std_inputs(raw_std_inputs, &files);
    let std_kept: Vec<Value> = inputs
        .iter()
        .map(|i| {
            json!({
                "id": i.id,
                "package": i.package,
                "bytes": i.source.len(),
                "sha256": sha256_hex(i.source.as_bytes()),
            })
        })
        .collect();
    let mut sources: BTreeMap<String, String> = inputs
        .iter()
        .map(|i| {
            (
                ace_core::source::packages::unit_key(&i.package, &i.id),
                i.source.clone(),
            )
        })
        .collect();
    for (name, source) in closure {
        app_sources.push((name.trim_end_matches(".at").to_string(), source.clone()));
    }
    for (id, source) in &app_sources {
        inputs.push(PackageModuleInput {
            package: "app".to_string(),
            version: "0.1.0".to_string(),
            id: id.clone(),
            source: source.clone(),
            provider: None,
        });
        sources.insert(
            ace_core::source::packages::unit_key("app", id),
            source.clone(),
        );
    }
    let mut caps = vec![
        PACKAGES_CAPABILITY.to_string(),
        RUNTIME_TEXT_CAPABILITY.to_string(),
    ];
    if needs_in {
        caps.push(ace_core::source::packages::IN_CAPABILITY.to_string());
    }
    let unit_key = ace_core::source::packages::unit_key;
    let origin_of = |key: &str| -> &'static str {
        if !key.starts_with("app::") {
            "std"
        } else if ASSEMBLED_CLOSURE_FILES
            .iter()
            .any(|f| unit_key("app", f.trim_end_matches(".at")) == key)
        {
            "closure"
        } else if key == "app::main" && synthetic {
            "synthetic-entry"
        } else {
            "entry"
        }
    };

    let bound = ace_core::source::packages::bind_packages_auto(&inputs, "app::main", &caps, BUDGET);
    let (binder, units, calls, fn_origins) = match bound {
        Ok(bound) => {
            let mut units = Vec::new();
            for (key, syntax) in &bound.units {
                let source = sources.get(key).map(String::as_str).unwrap_or("");
                units.push(module_unit(key, origin_of(key), source, syntax));
            }
            let mut calls = Vec::new();
            for (from, tos) in &bound.references {
                for to in tos {
                    calls.push(json!({
                        "from": from,
                        "from_fn": bound.origins.get(from).map(|o| o.2.clone()),
                        "to": to,
                        "to_fn": bound.origins.get(to).map(|o| o.2.clone()),
                    }));
                }
            }
            let fn_origins: BTreeMap<String, Value> = bound
                .origins
                .iter()
                .map(|(symbol, (package, module, name))| {
                    (
                        symbol.clone(),
                        json!({"unit": unit_key(package, module), "fn": name}),
                    )
                })
                .collect();
            (
                json!({"status": "accepted", "entry": bound.entry}),
                units,
                calls,
                fn_origins,
            )
        }
        Err(d) => (
            json!({
                "status": "rejected",
                "entry": "app::main",
                "error": {
                    "module": d.module,
                    "code": d.diagnostic.code,
                    "message": d.diagnostic.message,
                    "span": [d.diagnostic.span.start, d.diagnostic.span.end],
                },
            }),
            Vec::new(),
            Vec::new(),
            BTreeMap::new(),
        ),
    };
    Ok(json!({
        "binder": binder,
        "capabilities": caps,
        "std": {"kept": std_kept, "needs_in_capability": needs_in},
        "synthetic_entry": synthetic,
        "units": units,
        "calls": calls,
        "fn_origins": fn_origins,
    }))
}

fn inspect(request: &Request, entries: &[(String, PathBuf)]) -> Result<Value, String> {
    let reopened = reopen_assembled_profile(&request.config, &request.dir);
    let (closure, assembly) = match reopened {
        Ok((_bundle, closure)) => (Some(closure), json!({"status": "accepted"})),
        Err(error) => (None, json!({"status": "rejected", "error": error})),
    };
    let Some(closure) = closure else {
        return Ok(json!({
            "config": request.config,
            "dir": request.dir.display().to_string(),
            "assembly": assembly,
            "binder": {"status": "not_run", "reason": "assembly rejected"},
        }));
    };
    let (entry_modules, entry_report) = load_entries(entries, &request.config)?;
    let modules: Vec<Value> = closure
        .iter()
        .map(|(name, src)| {
            json!({
                "name": name,
                "bytes": src.len(),
                "sha256": sha256_hex(src.as_bytes()),
            })
        })
        .collect();
    let manifest_path = request.dir.join("manifest.json");
    let manifest: Value = serde_json::from_slice(
        &std::fs::read(&manifest_path)
            .map_err(|e| format!("read {}: {e}", manifest_path.display()))?,
    )
    .map_err(|e| format!("manifest.json is not JSON: {e}"))?;
    let bound = bind(&closure, &entry_modules)?;
    Ok(json!({
        "config": request.config,
        "dir": request.dir.display().to_string(),
        "assembly": assembly,
        "closure": modules,
        "entries": entry_report,
        "manifest": {
            "config": manifest.get("config"),
            "profile": manifest.get("profile"),
            "overlays": manifest.get("overlays"),
            "auto_parser_commit": manifest.get("auto_parser_commit"),
            "grammar_id": manifest.get("grammar_id"),
            "modules_digest": manifest.get("modules_digest"),
            "files": manifest.get("files"),
        },
        "binder": bound["binder"].clone(),
        "capabilities": bound["capabilities"].clone(),
        "std": bound["std"].clone(),
        "synthetic_entry": bound["synthetic_entry"].clone(),
        "units": bound["units"].clone(),
        "calls": bound["calls"].clone(),
        "fn_origins": bound["fn_origins"].clone(),
    }))
}

fn run() -> Result<Value, String> {
    let (requests, entries, _out) = parse_args()?;
    let mut profiles = Vec::new();
    for request in &requests {
        profiles.push(inspect(request, &entries)?);
    }
    Ok(json!({
        "schema": "m5-aace-module-inputs/1",
        "profiles": profiles,
    }))
}

fn main() {
    if std::env::args_os()
        .skip(1)
        .any(|a| a == "--help" || a == "-h")
    {
        eprintln!("{USAGE}");
        std::process::exit(2);
    }
    let out_path = match parse_args() {
        Ok(parsed) => parsed.2,
        Err(error) => {
            eprintln!("m5-module-inputs: {error}");
            std::process::exit(2);
        }
    };
    // The real binder recurses; use the same large stack as the reopen tests.
    let report = std::thread::Builder::new()
        .name("m5-module-inputs".into())
        .stack_size(32 * 1024 * 1024)
        .spawn(run)
        .expect("spawn m5-module-inputs thread")
        .join();
    let report = match report {
        Ok(Ok(report)) => report,
        Ok(Err(error)) => {
            eprintln!("m5-module-inputs: {error}");
            std::process::exit(3);
        }
        Err(_) => {
            eprintln!("m5-module-inputs: binder thread panicked");
            std::process::exit(4);
        }
    };
    let text = serde_json::to_string_pretty(&report).expect("report is JSON");
    match out_path {
        Some(path) => {
            if let Err(error) = std::fs::write(&path, text.as_bytes()) {
                eprintln!("m5-module-inputs: write {}: {error}", path.display());
                std::process::exit(3);
            }
        }
        None => println!("{text}"),
    }
}
