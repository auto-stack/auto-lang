//! Direct-AC identity is established before lookup, independently of cache contents.
//! Public release/legacy v3 preparations do not acquire an experimental mode.
use crate::preparation_cache::{CompileManifest, COMPILE_MANIFEST_FORMAT};
use ace_native::gen1_codegen::{Config, Readback};
use serde_json::{json, Value};
use std::path::Path;

pub const EXP_FORMAT: &str = "gen1-compile-experiment/1";
pub const PIN_ENV: &str = "ACE_GEN1_EXPERIMENT_EXPECT";

pub fn descriptor(config: &Config, caps: &[String], experiment: bool) -> Value {
    json!({
        "schema":"spark-gen1-native/1", "experiment":experiment,
        "isa":config.identity(), "abi":crate::DEBUG_ABI,
        "requested_caps":caps, "budget":crate::direct_ac::budget_json(),
        "owner":"app::main","quota":64u64 << 20,
        "middle_end":{"rules":"off","version":1,"parameters":{}}
    })
}

use ace_aac_syntax_conformance::gen1_native_record;
pub use gen1_native_record::digest;

pub fn format_of(descriptor: Option<&Value>) -> &'static str {
    if descriptor.is_some_and(|n| n["experiment"] == true) {
        EXP_FORMAT
    } else {
        COMPILE_MANIFEST_FORMAT
    }
}

// Only evidence from the actual producing round counts, never a new
// authorization or ISA read invented by a warm-cache consumer.
pub fn proof(
    desc: &Value,
    direct: &Value,
    key: &str,
    elf: &str,
    runtime: &str,
    bytes: usize,
) -> Result<String, String> {
    let experiment = desc["experiment"] == true;
    let isa = &desc["isa"];
    let config = Config::new(
        isa["opt_level"].as_str().ok_or("missing opt level")?,
        isa["regalloc_algorithm"]
            .as_str()
            .ok_or("missing regalloc")?,
    )?;
    let caps: Vec<String> = serde_json::from_value(desc["requested_caps"].clone())
        .map_err(|e| format!("invalid requested capabilities: {e}"))?;
    if gen1_native_record::canonical_caps(Some(&caps.join(",")))? != caps {
        return Err("noncanonical direct AC request".into());
    }
    if descriptor(&config, &caps, experiment) != *desc
        || (!experiment && config.identity() != Config::new("none", "backtracking")?.identity())
    {
        return Err("native configuration or requested capabilities do not match".into());
    }
    let auth = &direct["authorization"];
    let trace = &direct["stage_trace"];
    let units = direct["units"].as_u64().ok_or("missing unit count")? as usize;
    if direct["elf_blake3"] != elf
        || direct["elf_bytes"] != bytes
        || direct["runtime"]["blake3"] != runtime
        || direct["target"] != isa["target"]
        || direct["abi"] != isa["abi"]
        || direct["arm"] != "closures-platform-linux"
        || direct["lang_error"] != false
        || direct["rustc_invoked"] != false
        || direct["a2r_invoked"] != false
        || direct["compile_path"] != "direct-ac"
        || direct["codegen_backend"] != "cranelift"
        || trace["last_stage"] != "ready"
        || trace["unit_count"] != units
        || units == 0
        || auth["requested_caps"] != desc["requested_caps"]
        || auth["age_caps"] != false
        || !auth["host_imports"].is_array()
        || !auth["granted_caps"].as_array().is_some_and(|xs| {
            xs.iter()
                .all(|x| x.as_str().is_some_and(|s| caps.iter().any(|cap| cap == s)))
        })
        || ["requested_caps", "granted_caps", "host_imports"]
            .iter()
            .any(|f| auth[*f] != trace[*f])
    {
        return Err("direct AC authorization or unit coverage mismatch".into());
    }
    let reads: Readback = serde_json::from_value(trace["isa_readback"].clone())
        .map_err(|e| format!("missing or malformed ISA readback: {e}"))?;
    reads.verify(config.identity(), units)?;
    Ok(gen1_native_record::producer_digest(key, elf, desc, direct))
}

pub fn check_receipt(
    manifest: &CompileManifest,
    receipt: &Value,
    expected: Option<&Value>,
    cached: bool,
) -> Result<(), String> {
    let Some(id) = &manifest.native_id else {
        if expected.is_some() || gen1_native_record::has_native_record(receipt) {
            return Err("missing native identity".into());
        }
        return Ok(());
    };
    let desc = &receipt["native_config"];
    let key = manifest.key.as_deref().ok_or("missing native key")?;
    if digest(desc) != *id
        || expected.is_some_and(|d| d != desc)
        || format_of(Some(desc)) != manifest.format.as_deref().unwrap_or_default()
        || manifest.mode.as_deref() != Some("debug")
        || !manifest.rustc_args.is_empty()
        || receipt["effective_rustc_args"] != json!([])
        || receipt["rustc_args"] != json!([])
    {
        return Err("wrong native request identity".into());
    }
    if !cached && desc["requested_caps"] != json!(crate::direct_ac::requested_caps()?) {
        return Err("native request capabilities changed".into());
    }
    let producer = match receipt["cache_hit"].as_bool() {
        Some(false) if receipt.get("produced_by").is_none() => receipt,
        Some(true) if !cached => &receipt["produced_by"],
        _ => return Err("invalid producer provenance".into()),
    };
    if producer["cache_hit"] != false
        || producer.get("produced_by").is_some()
        || producer["native_config"] != *desc
        || producer["key"] != key
        || producer["compiler_digest"] != manifest.digest
        || [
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
        .any(|k| producer[*k] != receipt[*k])
    {
        return Err("native producer receipt mismatch".into());
    }
    let actual = proof(
        desc,
        &producer["generation_details"]["direct_ac"],
        key,
        &manifest.digest,
        &manifest.runtime_identity,
        receipt["compiler_bytes"]
            .as_u64()
            .ok_or("missing compiler size")? as usize,
    )?;
    if manifest.native_proof.as_deref() != Some(actual.as_str()) {
        return Err("native producer proof mismatch".into());
    }
    Ok(())
}

// New native receipts have exactly one serialization. This rejects duplicate
// keys even when serde_json::Value would otherwise discard the earlier value.
pub fn check_encoding(text: &str, receipt: &Value) -> Result<(), String> {
    if serde_json::to_string_pretty(receipt).map_err(|e| e.to_string())? != text {
        return Err("noncanonical native receipt".into());
    }
    Ok(())
}

pub fn consumer_pin() -> Result<Option<String>, String> {
    match std::env::var(PIN_ENV) {
        Ok(s) => Ok(Some(s)),
        Err(std::env::VarError::NotPresent) => Ok(None),
        _ => Err("invalid experiment pin".into()),
    }
}

// The pin is kept by the driver outside the output. It is minted only
// after checking the in-memory preparation result and this round's tools.
fn pin(root: &Path, manifest: &CompileManifest) -> Result<String, String> {
    let hash = |name: &str| {
        std::fs::read(root.join(name))
            .map(|bytes| blake3::hash(&bytes).to_hex().to_string())
            .map_err(|e| e.to_string())
    };
    Ok(format!(
        "{}:{}:{}:{}:{}:{}",
        manifest
            .native_id
            .as_deref()
            .ok_or("missing experiment identity")?,
        manifest.key.as_deref().ok_or("missing experiment key")?,
        manifest.digest,
        hash(crate::COMPILE_MANIFEST)?,
        hash(crate::TOOLS_MANIFEST)?,
        hash(crate::RECEIPT_FILE)?
    ))
}

pub fn verify_pin(root: &Path, m: &CompileManifest, expected: &str) -> Result<(), String> {
    if m.format.as_deref() != Some(EXP_FORMAT) || pin(root, m)? != expected {
        return Err("experiment expectation mismatch".into());
    }
    Ok(())
}

pub fn issue_pin(
    root: &Path,
    report: &crate::preparation_cache::PrepareReport,
    desc: &Value,
) -> Result<String, String> {
    let text =
        std::fs::read_to_string(root.join(crate::COMPILE_MANIFEST)).map_err(|e| e.to_string())?;
    let m = crate::preparation_cache::parse_compile_manifest(&text)?;
    if m.key.as_ref() != Some(&report.key)
        || report.receipt["native_config"] != *desc
        || m.native_id != Some(digest(desc))
        || m.digest != report.receipt["compiler_digest"]
        || m.format.as_deref() != Some(EXP_FORMAT)
    {
        return Err("experiment publication diverged from the producer".into());
    }
    let receipt =
        std::fs::read_to_string(root.join(crate::RECEIPT_FILE)).map_err(|e| e.to_string())?;
    check_encoding(&receipt, &report.receipt)?;
    let expected = pin(root, &m)?;
    crate::admit_bound(root, Some(crate::Gen1Mode::Debug), Some(&expected))?;
    Ok(expected)
}
