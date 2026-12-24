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
//!
//! PLAN-1457 `--identity <config>=<absolute-dir>`: the minimal identity
//! reader. The directory is reopened with the same strict validation, then a
//! driver that imports ONLY `app.profile_identity.*` is bound and executed on
//! the AV with no other closure module, and every value it reads is compared
//! in Auto with the directory's `manifest.json` (the eight count functions
//! with the lock, their only external source). The result lands in the
//! report's `identity` array; the pass/fail reading belongs to the scripts.
//!
//! `--identity-override <config>=<absolute .at file>` is a negative control:
//! the file replaces the reopened `profile_identity.at` in the reader's
//! program while the expectations stay those of the reopened directory, so a
//! wrong identity shows up as `BAD` fields instead of a silent pass.

use ace_aac_syntax_conformance::m4_profiles::{
    locked_profile, reopen_assembled_profile, ASSEMBLED_CLOSURE_FILES, GENERATED_MODULE_COUNT,
};
use ace_aac_syntax_conformance::BUDGET;
use ace_av_core::contract::{ExecOutcome, Value as AvValue};
use ace_av_core::ExecLimits;
use ace_core::runtime_contract::sha256_hex;
use ace_core::source::adapter::emit_resolved_packages_parts_profile;
use ace_core::source::adapter::RUNTIME_TEXT_CAPABILITY;
use ace_core::source::packages::{PackageModuleInput, PACKAGES_CAPABILITY};
use ace_core::source::resolve::resolve_with;
use ace_core::source::typecheck::typecheck_with;
use ace_core::source::SourceProfile;
use ace_core::verify::verify_auto_language;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

const USAGE: &str =
    "usage: m5-module-inputs <config>=<absolute-dir> [<config>=<absolute-dir> ...] \
                     [--entry <config>=<absolute .at file> ...] \
                     [--identity <config>=<absolute-dir> ...] \
                     [--identity-override <config>=<absolute .at file> ...] [--out <file>]";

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

fn parse_args() -> Result<
    (
        Vec<Request>,
        Vec<(String, PathBuf)>,
        Vec<Request>,
        Vec<(String, PathBuf)>,
        Option<PathBuf>,
    ),
    String,
> {
    let mut requests = Vec::new();
    let mut entries = Vec::new();
    let mut identities = Vec::new();
    let mut overrides = Vec::new();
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
        } else if s == "--identity" {
            let value = args
                .next()
                .ok_or_else(|| format!("missing <config>=<dir> after `--identity`; {USAGE}"))?;
            let value = value
                .into_string()
                .map_err(|_| format!("non-UTF-8 `--identity` value; {USAGE}"))?;
            let (config, dir) = split_pair(&value, "--identity", true)?;
            identities.push(Request { config, dir });
        } else if s == "--identity-override" {
            let value = args.next().ok_or_else(|| {
                format!("missing <config>=<file> after `--identity-override`; {USAGE}")
            })?;
            let value = value
                .into_string()
                .map_err(|_| format!("non-UTF-8 `--identity-override` value; {USAGE}"))?;
            overrides.push(split_pair(&value, "--identity-override", true)?);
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
    if requests.is_empty() && identities.is_empty() {
        return Err(format!(
            "expected at least one <config>=<absolute-dir> or --identity; {USAGE}"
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
    for (config, _) in &overrides {
        if !identities.iter().any(|r| &r.config == config) {
            return Err(format!(
                "`--identity-override` names config `{config}` which has no --identity directory; {USAGE}"
            ));
        }
    }
    Ok((requests, entries, identities, overrides, out))
}

/// One `(reader function, manifest key)` pair.
type IdentityField = (&'static str, &'static str);

const IDENTITY_STRINGS: [IdentityField; 10] = [
    ("config_name", "config"),
    ("profile_name", "profile"),
    ("generator_commit", "auto_parser_commit"),
    ("generator_banner", "generator"),
    ("grammar_source_sha256", "grammar_source_sha256"),
    ("grammar_name", "grammar_name"),
    ("grammar_id", "grammar_id"),
    ("source_hash", "source_hash"),
    ("domain_map_hash", "domain_map_hash"),
    ("modules_digest", "modules_digest"),
];
const IDENTITY_INTS: [IdentityField; 5] = [
    ("contract_version", "contract_version"),
    ("codec_version", "codec_version"),
    ("internal_page_elems", "internal_page_elems"),
    ("host_page_elems", "host_page_elems"),
    ("max_source_bytes", "max_source_bytes"),
];
/// Count functions exist only in the locked shape; their one external
/// source is the lock, in the identity unit's render order.
const LOCKED_COUNTS: [&str; 8] = [
    "n_tokens",
    "n_rules",
    "n_fields",
    "n_scan",
    "n_pratt",
    "start_rule",
    "n_domain_roles",
    "overlay_count",
];

/// Auto string literal.
fn auto_lit(s: &str) -> String {
    let mut out = String::from("\"");
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// An expected identity value with the type its function returns.
#[derive(Clone)]
enum Expected {
    Text(String),
    Int(u64),
}

impl Expected {
    fn literal(&self) -> String {
        match self {
            Expected::Text(text) => auto_lit(text),
            Expected::Int(int) => int.to_string(),
        }
    }
}

/// The minimal identity reader: imports only `app.profile_identity.*`. Each
/// function is compared inside Auto with the value expected from outside
/// and reported as one `OK <name>` or `BAD <name>` line, so no
/// int-to-string helper from another module is needed and the reader never
/// touches another closure module.
fn identity_reader(expected: &BTreeMap<String, Expected>) -> String {
    let mut src = String::new();
    for name in expected.keys() {
        src.push_str("use app.profile_identity.");
        src.push_str(name);
        src.push('\n');
    }
    src.push_str("fn main() Str {\n    var out = \"\"\n");
    for (name, value) in expected {
        src.push_str(&format!(
            "    if ({name}() == {}) {{ out = out + \"OK {name}\\n\" }}\n",
            value.literal()
        ));
        src.push_str(&format!(
            "    if ({name}() != {}) {{ out = out + \"BAD {name}\\n\" }}\n",
            value.literal()
        ));
    }
    src.push_str("    return out\n}\n");
    src
}

/// Expected value of every identity function: the directory's
/// `manifest.json`, `module_count` (always the five generated modules) and
/// the lock for the eight count functions.
fn expected_identity(manifest: &Value, config: &str) -> Result<BTreeMap<String, Expected>, String> {
    let text_of = |key: &str| -> Result<String, String> {
        match manifest.get(key) {
            Some(Value::String(s)) => Ok(s.clone()),
            Some(Value::Array(items)) => items
                .iter()
                .map(|item| {
                    item.as_str().map(str::to_string).ok_or_else(|| {
                        "manifest.json `overlays` is not a list of names".to_string()
                    })
                })
                .collect::<Result<Vec<_>, _>>()
                .map(|names| names.join(",")),
            Some(other) => Err(format!("manifest.json `{key}` is {other}")),
            None => Err(format!("manifest.json has no `{key}`")),
        }
    };
    let int_of = |key: &str| -> Result<u64, String> {
        manifest
            .get(key)
            .and_then(Value::as_u64)
            .ok_or_else(|| format!("manifest.json has no integer `{key}`"))
    };
    let mut expected = BTreeMap::new();
    for (name, key) in IDENTITY_STRINGS {
        expected.insert(name.to_string(), Expected::Text(text_of(key)?));
    }
    expected.insert(
        "overlay_list".to_string(),
        Expected::Text(text_of("overlays")?),
    );
    for (name, key) in IDENTITY_INTS {
        expected.insert(name.to_string(), Expected::Int(int_of(key)?));
    }
    expected.insert(
        "module_count".to_string(),
        Expected::Int(GENERATED_MODULE_COUNT as u64),
    );
    let locked = locked_profile(config).ok_or_else(|| format!("config `{config}` has no lock"))?;
    let counts = [
        locked.n_tokens,
        locked.n_rules,
        locked.n_fields,
        locked.n_scan,
        locked.n_pratt,
        locked.start_rule,
        locked.n_domain_roles,
        locked.overlay_count,
    ];
    for (name, count) in LOCKED_COUNTS.iter().zip(counts) {
        expected.insert((*name).to_string(), Expected::Int(u64::from(count)));
    }
    Ok(expected)
}

/// Bind and execute the minimal reader on the AV. The program holds exactly
/// `profile_identity` and the reader: no generated module, semantic module,
/// std module, query, host or semantic service is in it.
fn run_identity_reader(identity_source: &str, reader: &str) -> Result<Value, String> {
    let module = |id: &str, source: &str| PackageModuleInput {
        package: "app".to_string(),
        version: "0.1.0".to_string(),
        id: id.to_string(),
        source: source.to_string(),
        provider: None,
    };
    let inputs = vec![
        module("profile_identity", identity_source),
        module("main", reader),
    ];
    let caps = vec![
        PACKAGES_CAPABILITY.to_string(),
        RUNTIME_TEXT_CAPABILITY.to_string(),
    ];
    let bound = ace_core::source::packages::bind_packages_auto(&inputs, "app::main", &caps, BUDGET)
        .map_err(|d| format!("bind: {}: {}", d.module, d.diagnostic.message))?;
    let mut units = Vec::new();
    for (key, syntax) in &bound.units {
        let source = if key == "app::main" {
            reader
        } else {
            identity_source
        };
        units.push(module_unit(key, "identity-only", source, syntax));
    }
    let mut calls = Vec::new();
    for (from, tos) in &bound.references {
        for to in tos {
            calls.push(json!({"from": from, "to": to}));
        }
    }
    let resolved = resolve_with(&bound.program, &caps, SourceProfile::Auto)
        .map_err(|e| format!("resolve: {e:?}"))?;
    typecheck_with(&resolved, SourceProfile::Auto).map_err(|e| format!("typecheck: {e:?}"))?;
    let parts = emit_resolved_packages_parts_profile(
        &resolved,
        &bound,
        "m5_identity_reader",
        SourceProfile::Auto,
    )
    .map_err(|e| format!("emit: {e:?}"))?;
    let checked = verify_auto_language(parts.bundle).map_err(|e| format!("verify: {e:?}"))?;
    let mir = ace_lowering::lower_checked_auto_language(&checked, "d_main", 1)
        .map_err(|e| format!("lower: {e:?}"))?;
    let verified = ace_av_core::verify_mir(&mir).map_err(|e| format!("verify_mir: {e:?}"))?;
    let abc = ace_av_core::encode_abc(verified.module()).map_err(|e| format!("encode: {e:?}"))?;
    let decoded = ace_av_core::decode_abc(&abc.to_flat()).map_err(|e| format!("decode: {e:?}"))?;
    let loaded = ace_av_core::verify_abc(decoded, &verified.module().owner)
        .map_err(|e| format!("verify_abc: {e:?}"))?;
    let started = std::time::Instant::now();
    let (outcome, _) = ace_av_core::av::execute_entry(
        &loaded,
        &ExecLimits::default(),
        &ace_av_core::CancelFlag::default(),
        &[],
    );
    let text = match outcome {
        ExecOutcome::Success {
            value: AvValue::Str(text),
            ..
        } => String::from_utf8(text.bytes().to_vec())
            .map_err(|e| format!("reader output is not UTF-8: {e}"))?,
        ExecOutcome::Success { value, .. } => return Err(format!("reader returned {value:?}")),
        other => return Err(format!("reader execution: {other:?}")),
    };
    Ok(json!({
        "units": units,
        "calls": calls,
        "lines": text.lines().map(str::to_string).collect::<Vec<_>>(),
        "seconds": started.elapsed().as_secs_f64(),
    }))
}

/// Strict reopen, then the minimal reader. A rejected directory is reported
/// and nothing is read from it.
fn inspect_identity(request: &Request, overrides: &[(String, PathBuf)]) -> Result<Value, String> {
    let closure = match reopen_assembled_profile(&request.config, &request.dir) {
        Ok((_, closure)) => closure,
        Err(error) => {
            return Ok(json!({
                "config": request.config,
                "dir": request.dir.display().to_string(),
                "assembly": {"status": "rejected", "error": error},
            }))
        }
    };
    let manifest_path = request.dir.join("manifest.json");
    let manifest: Value = serde_json::from_slice(
        &std::fs::read(&manifest_path)
            .map_err(|e| format!("read {}: {e}", manifest_path.display()))?,
    )
    .map_err(|e| format!("manifest.json is not JSON: {e}"))?;
    let expected = expected_identity(&manifest, &request.config)?;
    let reader = identity_reader(&expected);
    let mut identity_source = closure
        .iter()
        .find(|(name, _)| name == "profile_identity.at")
        .map(|(_, src)| src.clone())
        .ok_or_else(|| "reopened closure has no profile_identity.at".to_string())?;
    let mut override_report = Value::Null;
    if let Some((_, path)) = overrides.iter().find(|(c, _)| c == &request.config) {
        let raw = std::fs::read(path).map_err(|e| {
            format!(
                "--identity-override file {} cannot be read: {e}",
                path.display()
            )
        })?;
        identity_source = String::from_utf8(raw).map_err(|e| {
            format!(
                "--identity-override file {} is not UTF-8: {e}",
                path.display()
            )
        })?;
        override_report = json!({
            "path": path.display().to_string(),
            "bytes": identity_source.len(),
            "sha256": sha256_hex(identity_source.as_bytes()),
        });
    }
    let run = run_identity_reader(&identity_source, &reader)?;
    let bad: Vec<String> = run["lines"]
        .as_array()
        .map(|lines| {
            lines
                .iter()
                .filter_map(|l| l.as_str())
                .filter(|l| l.starts_with("BAD "))
                .map(|l| l[4..].to_string())
                .collect()
        })
        .unwrap_or_default();
    let read_count = run["lines"].as_array().map(|l| l.len()).unwrap_or(0);
    Ok(json!({
        "config": request.config,
        "dir": request.dir.display().to_string(),
        "assembly": {"status": "accepted"},
        "expected": expected
            .iter()
            .map(|(name, value)| (name, value.literal()))
            .collect::<BTreeMap<&String, String>>(),
        "identity_source_sha256": sha256_hex(identity_source.as_bytes()),
        "reader_source_sha256": sha256_hex(reader.as_bytes()),
        "identity_source": identity_source,
        "reader_source": reader,
        "override": override_report,
        "run": run,
        "read_count": read_count,
        "bad": bad,
    }))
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
    let (requests, entries, identities, overrides, _out) = parse_args()?;
    let mut profiles = Vec::new();
    for request in &requests {
        profiles.push(inspect(request, &entries)?);
    }
    let mut identity = Vec::new();
    for request in &identities {
        identity.push(inspect_identity(request, &overrides)?);
    }
    Ok(json!({
        "schema": "m5-aace-module-inputs/1",
        "profiles": profiles,
        "identity": identity,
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
        Ok(parsed) => parsed.4,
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
