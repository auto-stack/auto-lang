//! Spark native receipt schema shared by two independent readers.
use serde_json::{json, Value};
/// Capabilities the driver's reachable platform imports may consume. The
/// lowering still authorizes only what the entry reaches; the record saves
/// both the requested list and the link outcome.
const REQUESTED_CAPS: &[&str] = &[
    "platform.clock",
    "platform.mem",
    "platform.io.write",
    "platform.io.stdout",
    "platform.io.stderr",
    "platform.io.stdin",
    "platform.file",
    "platform.file.path",
    "platform.env",
    "platform.entropy",
    "platform.process",
    "platform.process.argv",
];

/// Requested platform grants. The default is the documented sys grant
/// vector; `AAC1448_REQUEST_CAPS` may only narrow it (subset), never widen.
pub fn requested_caps() -> Result<Vec<String>, String> {
    canonical_caps(
        std::env::var("AAC1448_REQUEST_CAPS")
            .map(Some)
            .or_else(|err| match err {
                std::env::VarError::NotPresent => Ok(None),
                _ => Err("AAC1448_REQUEST_CAPS must be valid UTF-8".to_owned()),
            })?
            .as_deref(),
    )
}

pub fn canonical_caps(raw: Option<&str>) -> Result<Vec<String>, String> {
    let Some(raw) = raw else {
        return Ok(REQUESTED_CAPS.iter().map(|s| (*s).to_owned()).collect());
    };
    let mut out = Vec::new();
    for item in raw.split(',') {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        if !REQUESTED_CAPS.iter().any(|known| *known == item) {
            return Err(format!(
                "AAC1448_REQUEST_CAPS may not request unknown/extra capability `{item}`"
            ));
        }
        if !out.iter().any(|seen| seen == item) {
            out.push(item.to_owned());
        }
    }
    out.sort_by_key(|cap| REQUESTED_CAPS.iter().position(|item| *item == cap));
    Ok(out)
}

pub fn digest(value: &Value) -> String {
    let mut canonical = value.clone();
    canonical.sort_all_objects();
    blake3::hash(&serde_json::to_vec(&canonical).expect("JSON value"))
        .to_hex()
        .to_string()
}

// A legacy preparation is eligible only if neither this receipt nor the
// producer it references carries the new native identity.
pub fn has_native_record(receipt: &Value) -> bool {
    [receipt, &receipt["produced_by"]].into_iter().any(|r| {
        r.get("native_config").is_some()
            || r.pointer("/generation_details/direct_ac/stage_trace/isa_readback")
                .is_some()
            || r["key"]
                .as_str()
                .is_some_and(|k| k.starts_with("exp1-") || k.starts_with("ac1-"))
    })
}

pub fn producer_digest(key: &str, elf: &str, desc: &Value, direct: &Value) -> String {
    digest(&json!([key, elf, desc, direct]))
}

/// Fields about the original compiler must survive a cache hit unchanged.
/// The current Worker and Bridge are validated separately and may change.
pub fn same_production(receipt: &Value, producer: &Value) -> bool {
    [
        "schema",
        "format",
        "mode",
        "compile_path",
        "codegen_backend",
        "target",
        "abi",
        "frontend",
        "implementation",
        "execution_target",
        "comparison_only",
        "backend",
        "purpose",
        "cache_scope",
        "fingerprint",
        "compiler_bytes",
        "runtime_identity",
        "tool_identity",
        "rustc_identity_digest",
        "linker_identity",
        "rustc_args",
        "effective_rustc_args",
    ]
    .iter()
    .all(|k| receipt.get(*k).is_some() && producer.get(*k) == receipt.get(*k))
}

// A legacy event fixture can omit tools. Never let that compatibility
// path hide a conflicting compiler key present in a real preparation.
fn check_tool_binding(
    root: &std::path::Path,
    fields: &std::collections::HashMap<&str, &str>,
    native: bool,
) -> Result<(), String> {
    let text = match std::fs::read_to_string(root.join("tools.manifest")) {
        Err(e) if !native && e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        other => other.map_err(|e| format!("event tools: {e}"))?,
    };
    let lines: Vec<_> = text.lines().collect();
    if !native && lines.len() == 6 && !lines.iter().any(|line| line.starts_with("compiler_key ")) {
        return Ok(());
    }
    let [bridge, _, _, worker, _, _, bridge_protocol, worker_protocol, metadata @ ..] =
        lines.as_slice()
    else {
        return Err("invalid event tools manifest".into());
    };
    if *bridge != "ace-aac-bridge"
        || *worker != "gen1-worker"
        || *bridge_protocol != "protocol ace-aac-bridge aq01/ar01"
        || *worker_protocol != "protocol gen1-worker gen1worker/1"
        || metadata.len() != 4
    {
        return Err("invalid event tools header or field count".into());
    }
    for (tool_field, field) in [
        ("compiler_key", "key"),
        ("mode", "mode"),
        ("compile_path", "compile_path"),
        ("codegen_backend", "codegen_backend"),
    ] {
        let expected = fields
            .get(field)
            .ok_or_else(|| format!("missing event {field}"))?;
        let mut values = metadata
            .iter()
            .filter_map(|line| line.split_once(' '))
            .filter(|(name, _)| *name == tool_field);
        if values.next() != Some((tool_field, *expected)) || values.next().is_some() {
            return Err(format!("event tools {tool_field} mismatch"));
        }
    }
    Ok(())
}

// The syntax consumer does not link the producer. Recompute its binding
// from the actual manifest, producer record and ELF at every admission.
pub(crate) fn admit_record(
    root: &std::path::Path,
    fields: &std::collections::HashMap<&str, &str>,
    manifest: &str,
    fingerprint: &str,
    elf: &str,
    size: usize,
    experiment: bool,
) -> Result<(), String> {
    let key = fields.get("key").copied().unwrap_or_default();
    let native = key.starts_with("ac1-") || experiment;
    check_tool_binding(root, fields, native)?;
    let path = root.join("preparation.receipt.json");
    let raw = match std::fs::read_to_string(path) {
        Err(e) if !native && e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        other => other.map_err(|e| format!("event receipt: {e}"))?,
    };
    let r: Value = serde_json::from_str(&raw).map_err(|e| format!("event receipt: {e}"))?;
    // Check both paths before the non-native early return. A cache hit also
    // carries the original preparation, which must agree with this manifest.
    let check_frontend = |record: &Value| -> Result<(), String> {
        for field in ["frontend", "frontend_mode", "implementation"] {
            if record[field].as_str() != fields.get(field).copied() {
                return Err(format!(
                    "event receipt {field} differs from compile.manifest"
                ));
            }
        }
        if record["handwritten_syntax_files"].as_u64() != Some(0) {
            return Err("event receipt requires handwritten_syntax_files=0".into());
        }
        Ok(())
    };
    check_frontend(&r)?;
    if r.get("produced_by").is_some() || r["cache_hit"] == true {
        check_frontend(&r["produced_by"])?;
    }
    if !native {
        if has_native_record(&r)
            || r.get("key").is_some_and(|value| value != key)
            || r.get("compiler_digest").is_some_and(|value| value != elf)
            || r.get("fingerprint")
                .is_some_and(|value| value != fingerprint)
        {
            return Err("stripped or conflicting event preparation identity".into());
        }
        return Ok(());
    }
    let producer = match r["cache_hit"].as_bool() {
        Some(true) => &r["produced_by"],
        Some(false) if r.get("produced_by").is_none() => &r,
        _ => return Err("missing or inconsistent event producer".into()),
    };
    let mut header = manifest.lines().skip(2);
    let runtime = header.next().ok_or("missing event runtime")?;
    let tool = header.next().ok_or("missing event compiler identity")?;
    if !same_production(&r, producer)
        || [
            "mode",
            "compile_path",
            "codegen_backend",
            "target",
            "abi",
            "frontend",
            "implementation",
            "execution_target",
            "backend",
            "purpose",
            "linker_identity",
            "rustc_identity_digest",
        ]
        .iter()
        .any(|k| fields.get(k).is_none() || r[*k].as_str() != fields.get(k).copied())
        || r["runtime_identity"] != runtime
        || r["tool_identity"] != tool
        || r["cache_scope"] != "gen1-compile-entry"
        || r["comparison_only"] != false
        || r["effective_rustc_args"] != json!([])
        || r["rustc_args"] != json!([])
    {
        return Err("event native producer receipt mismatch".into());
    }
    let desc = &r["native_config"];
    let isa = &desc["isa"];
    let d = &producer["generation_details"]["direct_ac"];
    if serde_json::to_string_pretty(&r).map_err(|e| e.to_string())? != raw
        || r["schema"] != "aac-gen1-preparation/1"
        || r["format"] != "gen1-prep-cache/2"
        || r["mode"] != "debug"
        || r["key"] != key
        || r["fingerprint"] != fingerprint
        || r["compiler_digest"] != elf
        || r["compiler_bytes"] != size
        || producer["cache_hit"] != false
        || producer.get("produced_by").is_some()
        || producer["key"] != key
        || producer["native_config"] != *desc
        || producer["compiler_digest"] != elf
        || producer["fingerprint"] != fingerprint
        || desc["experiment"] != experiment
        || desc["requested_caps"] != json!(requested_caps()?)
        || desc["schema"] != "spark-gen1-native/1"
        || isa["target"] != "aarch64-unknown-linux-gnu"
        || isa["abi"] != "aapcs64/priv-i32-bool-v1"
        || isa["flags"]["opt_level"] != isa["opt_level"]
        || isa["flags"]["regalloc_algorithm"] != isa["regalloc_algorithm"]
        || (!experiment
            && (isa["opt_level"] != "none" || isa["regalloc_algorithm"] != "backtracking"))
        || d["elf_blake3"] != elf
        || d["elf_bytes"] != size
        || d["target"] != isa["target"]
        || d["abi"] != isa["abi"]
        || d["runtime"]["blake3"] != r["runtime_identity"]
        || d["authorization"]["requested_caps"] != desc["requested_caps"]
        || d["units"].as_u64().unwrap_or_default() == 0
        || d["stage_trace"]["isa_readback"]["isa_reads"] != d["units"]
        || fields.get("native_id").copied() != Some(digest(desc).as_str())
        || fields.get("native_proof").copied() != Some(producer_digest(key, elf, desc, d).as_str())
    {
        return Err("event native preparation identity mismatch".into());
    }
    Ok(())
}
