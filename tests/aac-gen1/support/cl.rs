//! M8 CL acceptance for the explicit producer and the read-only consumer.
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{collections::BTreeMap, fs, path::Path};

// Frozen before replay from the 47-file suite, independently of measured
// outcomes. PLAN-1525 §7 records the source rules and serialization; PLAN-1536
// graduated `av.parity.1370.async-borrow-capture-rejects` from `named_gap`
// (`M8-DIAG-TAXONOMY`, 27 -> 26) to direct `PASS` (646 -> 647).
const M8_ROWS: &str = "4622b584ad64f73524a502857da8cc5e47ae6600eb9e7094f50d6296bf1c0a78";
pub const SUITE: &str = "939069704eed636a827215f41f16c573c8f8ffbad6deca5a2764b5f7eccc66cc";

// Read the frozen suite contract and hash its selected files. Re-parsing all
// 821 programs for every generation belongs to the explicit matrix replay.
fn suite_files() -> Result<BTreeMap<String, String>, String> {
    use auto_test_case::{
        admission::{read_bounded, Limits},
        atom,
        discovery::SUITE_FENCE_LANGUAGE,
        document::CaseDocument,
        suite::{decode_suite, selected_files},
    };
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/auto-lang/test/cases");
    let limits = Limits::defaults();
    let read = |rel: &str| {
        read_bounded(
            &base.join(rel),
            "max_document_bytes",
            limits.max_document_bytes,
        )
        .map_err(|e| e.to_string())
    };
    let bytes = read("language.suite.ad")?;
    if format!("{:x}", Sha256::digest(&bytes)) != SUITE {
        return Err("stale CL suite".into());
    }
    let doc = CaseDocument::parse_with(&bytes, &limits).map_err(|e| e.to_string())?;
    let mut fences = doc
        .fences()
        .iter()
        .filter(|f| f.language == SUITE_FENCE_LANGUAGE);
    let fence = fences.next().ok_or("missing suite contract")?;
    if fences.next().is_some() {
        return Err("ambiguous suite contract".into());
    }
    let text = std::str::from_utf8(doc.payload_bytes(fence)).map_err(|e| e.to_string())?;
    let value = atom::parse_contract(text).map_err(|e| e.to_string())?;
    let suite = decode_suite(&value).map_err(|e| e.to_string())?;
    let mut files = BTreeMap::new();
    for path in selected_files(&suite) {
        let name = Path::new(&path)
            .file_name()
            .and_then(|s| s.to_str())
            .ok_or("invalid CL filename")?;
        let hash = format!("{:x}", Sha256::digest(read(&path)?));
        if files.insert(name.to_owned(), hash).is_some() {
            return Err(format!("ambiguous CL file {name}"));
        }
    }
    if files.len() != 47 {
        return Err("incomplete CL suite".into());
    }
    Ok(files)
}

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
    let files = suite_files()?;
    let mut observed = std::collections::BTreeSet::new();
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
        observed.insert(name);
        if r["case_file_sha256"]
            != *files
                .get(name)
                .ok_or_else(|| format!("undeclared CL file {name}"))?
        {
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
        if r["status"] == "PASS"
            && (expect == "success" || expect.starts_with("error:run:"))
            && (r["phase"] != "run" || r["channel"].as_str().is_none_or(str::is_empty))
        {
            return Err(format!("CL PASS lacks execution: {}", r["case"]));
        }
        for (i, stage) in ["error:parse:", "error:resolve:", "error:verify:"]
            .iter()
            .enumerate()
        {
            if expect.starts_with(stage) {
                negative[i] += 1;
                if r["phase"]
                    .as_str()
                    .is_none_or(|s| s.is_empty() || s == "run")
                    || r["channel"] != ""
                    || !r["evidence"].as_object().is_some_and(|v| v.is_empty())
                    || (r["status"] == "PASS" && r["code"] != expect.strip_prefix(*stage).unwrap())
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
    if observed.len() != 47 || negative != [11, 110, 23] || diagnostic != 26 || python != 67 {
        return Err(format!(
            "CL counts: {} files, {negative:?} negatives, {diagnostic} taxonomy, {python} Python",
            observed.len()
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
