//! M8 CL acceptance for the explicit producer and the read-only consumer.
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::Path};

// Frozen before replay from the 47-file suite, independently of measured
// outcomes. PLAN-1525 §7 records the source rules and serialization.
const M8_ROWS: &str = "70008d5e11f36814c6d0cfba2c7bc5320bc70ebdd3392ecd8547a5493770442c";
pub const SUITE: &str = "939069704eed636a827215f41f16c573c8f8ffbad6deca5a2764b5f7eccc66cc";

pub fn verify(receipt: &Value, rows: &[Value]) -> Result<(), String> {
    if receipt["schema"] != "aac-cl-receipt/1"
        || receipt["rows_total"] != 821
        || rows.len() != 821
        || receipt["suite_sha256"] != SUITE
        || receipt["denominator"] != 752
        || receipt["rows"].as_array().map(Vec::as_slice) != Some(rows)
    {
        return Err("CL suite, denominator or receipt/JSONL discrepancy".into());
    }
    let mut hash = Sha256::new();
    let mut files = BTreeMap::new();
    let suite = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/auto-lang/test/cases");
    let digest = |p: &Path| {
        fs::read(p)
            .map(|b| format!("{:x}", Sha256::digest(b)))
            .map_err(|e| e.to_string())
    };
    if digest(&suite.join("language.suite.ad"))? != SUITE {
        return Err("stale CL suite".into());
    }
    let mut counts = BTreeMap::new();
    let mut negative = [0; 3];
    let mut diagnostic = 0;
    let mut python = 0;
    for r in rows {
        for (n, field) in ["case", "check", "case_file", "expect", "status"]
            .iter()
            .enumerate()
        {
            let v = r[*field]
                .as_str()
                .filter(|s| !s.is_empty() && !s.contains(['\t', '\r', '\n']))
                .ok_or_else(|| format!("invalid CL field {field}"))?;
            if n != 0 {
                hash.update(b"\t");
            }
            hash.update(v.as_bytes());
        }
        hash.update(b"\n");
        let name = r["case_file"].as_str().unwrap();
        if !files.contains_key(name) {
            if name.contains(['/', '\\']) || !name.ends_with(".case.ad") {
                return Err("invalid case filename".into());
            }
            files.insert(name, digest(&suite.join("language").join(name))?);
        }
        if r["case_file_sha256"] != files[name] {
            return Err(format!("stale CL case file: {name}"));
        }
        *counts
            .entry(r["status"].as_str().unwrap())
            .or_insert(0usize) += 1;
        if r["status"] == "named_gap" {
            diagnostic += usize::from(r["gap_code"] == "M8-DIAG-TAXONOMY");
            python += usize::from(r["gap_code"] == "AC-SCOPE-PYTHON");
        }
        let expect = r["expect"].as_str().unwrap();
        for (i, stage) in ["error:parse:", "error:resolve:", "error:verify:"]
            .iter()
            .enumerate()
        {
            if expect.starts_with(stage) {
                negative[i] += 1;
                if r["phase"] == "run"
                    || r["channel"] != ""
                    || r["evidence"].get("executable_blake3").is_some()
                {
                    return Err(format!(
                        "compile-time rejection reached execution: {}",
                        r["case"]
                    ));
                }
            }
        }
    }
    if receipt["status_counts"] != serde_json::json!(counts) {
        return Err("CL status count disagreement".into());
    }
    if files.len() != 47 || negative != [11, 110, 23] || diagnostic != 27 || python != 67 {
        return Err(format!(
            "CL counts: {} files, {negative:?} negatives, {diagnostic} taxonomy, {python} Python",
            files.len()
        ));
    }
    let actual = format!("{:x}", hash.finalize());
    if actual != M8_ROWS {
        return Err(format!("M8 ordered CL oracle mismatch: {actual}"));
    }
    Ok(())
}

pub fn read(dir: &Path, label: &str) -> Result<Vec<Value>, String> {
    let document =
        fs::read(dir.join(format!("{label}-cl-receipt.json"))).map_err(|e| e.to_string())?;
    let receipt: Value = serde_json::from_slice(&document).map_err(|e| e.to_string())?;
    let body = fs::read_to_string(dir.join(format!("{label}-cl-rows.jsonl")))
        .map_err(|e| e.to_string())?;
    let rows = body
        .lines()
        .map(serde_json::from_str)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| e.to_string())?;
    let root = dir.parent().ok_or("CL input has no preparation root")?;
    let compiler = root.join(label).join(if label == "gen1" {
        "release"
    } else {
        "compile"
    });
    let driver = if label == "gen1" {
        compiler.join("driver.manifest")
    } else {
        root.join(label)
            .join("boot")
            .join(format!("{label}.manifest"))
    };
    let id = &receipt["tool_identity"];
    if receipt["generation"] != label
        || id["gen1_dir"] != compiler.to_str().ok_or("invalid compiler path")?
    {
        return Err(format!("stale CL producer: {label}"));
    }
    for (key, file) in [
        ("driver_manifest_blake3", driver),
        ("tools_manifest_blake3", compiler.join("tools.manifest")),
        ("compile_manifest_blake3", compiler.join("compile.manifest")),
    ] {
        if id[key]
            != blake3::hash(&fs::read(file).map_err(|e| e.to_string())?)
                .to_hex()
                .as_str()
        {
            return Err(format!("stale {label} {key}"));
        }
    }
    verify(&receipt, &rows).map_err(|e| format!("{label}: {e}"))?;
    Ok(rows)
}
