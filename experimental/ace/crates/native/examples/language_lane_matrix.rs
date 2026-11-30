//! PLAN-1163 T-01: direct-AC coverage matrix over the shared corpus.
//!
//! Read the extracted corpus rows (case id, source, its own oracle) and run
//! the LANGUAGE lane a native consumer would use: the AV language frontend
//! (`compile_language_source_with_metadata`), the shared language lowering
//! (`lower_checked_auto_language`), `verify_mir` and the per-function unit
//! split. The probe reports WHERE each row stops (frontend diagnostic,
//! lowering, MIR verify, unit split, frontend panic) and, on success, the MIR
//! instruction families the module actually uses — the input to the
//! per-family plan. It never executes a PE and never rewrites a corpus row.
use std::collections::BTreeMap;
use std::fs;

type Stop = (&'static str, String, Option<String>);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    let cases: serde_json::Value = serde_json::from_str(&fs::read_to_string(&args[1])?)?;
    let cases = cases.as_array().ok_or("expected an array")?;
    let mut out: Vec<serde_json::Value> = Vec::new();
    for c in cases {
        let case = c["case"].as_str().unwrap_or("?").to_string();
        let source = c["source"].as_str().unwrap_or("").to_string();
        let path = c["path"].as_str().unwrap_or("main.at").to_string();
        let caps: Vec<String> = c["caps"]
            .as_array()
            .map(|a| a.iter().filter_map(|v| v.as_str().map(str::to_string)).collect())
            .unwrap_or_default();
        let has_ct = source.contains('#');
        let mut row = serde_json::json!({
            "case": case,
            "path": path,
            "syntax": c["syntax"].clone(),
            "issue": c["issue"].clone(),
            "ct": has_ct,
            "multi_file": c["files"].as_array().map(|f| !f.is_empty()).unwrap_or(false),
        });
        // A frontend panic is a matrix fact, not a probe abort: the corpus is
        // shared with the AV lane, and a panic here is one of the
        // first-failure classes T-01 must report.
        let default_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            run_case(&source, &path, &caps)
        }));
        std::panic::set_hook(default_hook);
        match result {
            Ok(Ok(extra)) => {
                for (k, v) in extra {
                    row[k] = v;
                }
            }
            Ok(Err((stop, code, detail))) => {
                row["stop"] = stop.into();
                row["code"] = code.into();
                if let Some(detail) = detail {
                    row["message"] = detail.into();
                }
            }
            Err(payload) => {
                let msg = payload
                    .downcast_ref::<&str>()
                    .map(|s| s.to_string())
                    .or_else(|| payload.downcast_ref::<String>().cloned())
                    .unwrap_or_else(|| "panic".to_string());
                row["stop"] = "panic".into();
                row["code"] = msg.chars().take(140).collect::<String>().into();
            }
        }
        out.push(row);
    }
    let mut stops: BTreeMap<String, u64> = BTreeMap::new();
    let mut codes: BTreeMap<String, u64> = BTreeMap::new();
    let mut fam: BTreeMap<String, u64> = BTreeMap::new();
    for r in &out {
        let stop = r["stop"].as_str().unwrap_or("?");
        *stops.entry(stop.to_string()).or_insert(0) += 1;
        if stop != "none" {
            let key = format!("{}:{}", stop, r["code"].as_str().unwrap_or(""));
            *codes.entry(key).or_insert(0) += 1;
        }
        if let Some(instrs) = r.get("instrs").and_then(|v| v.as_object()) {
            for (k, v) in instrs {
                *fam.entry(k.clone()).or_insert(0) += v.as_u64().unwrap_or(0);
            }
        }
    }
    let doc = serde_json::json!({
        "schema": "plan-1163/language-lane-matrix/1",
        "rows": out,
        "stops": stops,
        "codes": codes,
        "families": fam,
    });
    fs::write(&args[2], serde_json::to_vec_pretty(&doc)?)?;
    println!("matrix written to {}", args[2]);
    Ok(())
}

fn run_case(
    source: &str,
    path: &str,
    caps: &[String],
) -> Result<Vec<(String, serde_json::Value)>, Stop> {
    let compiled = ace_core::source::adapter::compile_language_source_with_metadata(
        source,
        path,
        caps,
        |program, _projected, has_instances| {
            if has_instances {
                ace_source_query::instantiate_auto_program(program, path, caps)?;
            }
            Ok(())
        },
    )
    .map_err(|ds| {
        let d = ds.first();
        (
            "frontend",
            d.map(|d| d.code.clone()).unwrap_or_default(),
            d.map(|d| {
                format!(
                    "{:?}: {}",
                    d.stage,
                    d.message.chars().take(140).collect::<String>()
                )
            }),
        )
    })?;
    let compiled = compiled.0;
    let mir =
        ace_lowering::lower_checked_auto_language(&compiled.checked, "d_main", 0).map_err(|e| {
            (
                "lowering",
                format!("{e:?}").chars().take(160).collect::<String>(),
                None,
            )
        })?;
    let verified = ace_av_core::mir_verify::verify_mir(&mir)
        .map_err(|e| ("verify", e.code().to_string(), None))?;
    let units = ace_av::cache::split_units(verified.module())
        .map_err(|e| ("units", e.chars().take(160).collect::<String>(), None))?;
    let mut fam: BTreeMap<String, u64> = BTreeMap::new();
    for f in &mir.funcs {
        for b in &f.blocks {
            for i in &b.instrs {
                let dbg = format!("{i:?}");
                let name: String = dbg
                    .chars()
                    .take_while(|ch| ch.is_alphanumeric() || *ch == '_')
                    .collect();
                *fam.entry(name).or_insert(0) += 1;
            }
        }
    }
    Ok(vec![
        ("stop".into(), "none".into()),
        ("units".into(), units.len().into()),
        ("funcs".into(), mir.funcs.len().into()),
        ("profile".into(), mir.profile.clone().into()),
        ("imports".into(), mir.imports.len().into()),
        ("host_imports".into(), mir.host_imports.len().into()),
        ("globals".into(), mir.globals.len().into()),
        ("init".into(), mir.init.len().into()),
        (
            "instrs".into(),
            serde_json::to_value(&fam).unwrap_or(serde_json::Value::Null),
        ),
    ])
}