//! PLAN-1483 V-02. Run AV over exactly the ABC consumed by this Worker.
//! Keep raw observations outside timed trials, including the exit transport
//! before the Worker decodes the authenticated Spark trap.
use super::*;
use mode_diff::{compare_compile_observations, CompileObservation, ExecutedOutcome};

pub(super) const CASES: [&str; 8] = [
    "14",
    "257",
    "43",
    "17",
    "42",
    "missing_name",
    "trap",
    "overflow",
];

pub(super) fn capture(
    row: &mut Value,
    expected: &Expected,
    nonce: &str,
    outcome: &Value,
    mut trace: Value,
) -> Result<()> {
    let mut origin = trace["snapshot"].take();
    let report = origin["report"]
        .as_str()
        .ok_or("missing complete Worker snapshot")?;
    if report.trim_end() != row["report"] {
        return Err("Worker trace and original report differ".into());
    }
    row["positions"] = json!(mode_diff::extract_positions(report));
    row["report"] = origin["report"].take();
    row["abc"] = origin
        .get_mut("abc")
        .ok_or("missing snapshot ABC field")?
        .take();
    row["value"] = Value::Null;
    row["av_trap"] = Value::Null;
    row["av_span"] = Value::Null;
    row["av_resources"] = Value::Null;
    row["stages_ns"]["av"] = Value::Null;
    if let Some(bytes) = serde_json::from_value::<Option<Vec<u8>>>(row["abc"].clone())? {
        row["abc_blake3"] = json!(blake3::hash(&bytes).to_string());
        let start = Instant::now();
        let (executed, av) = verify_av(&bytes, expected)?;
        row["stages_ns"]["av"] = json!(ns(start));
        match executed {
            ExecOutcome::Success {
                value: AvValue::I32(n),
                ..
            } => row["value"] = json!(n),
            ExecOutcome::Trap { kind, span } => {
                row["av_trap"] = json!(kind.code());
                row["av_span"] = json!(span.map(|s| [s.func, s.start, s.end]));
            }
            _ => return Err("unexpected AV outcome".into()),
        }
        row["av_resources"] = json!({
            "frames_remaining": av.frames_remaining,
            "live_buffers": av.arena.as_ref().map(|a| a.live()),
            "peak_slot_bytes": av.peak_slot_bytes,
        });
    }
    let mut worker = outcome.clone();
    worker["nonce"] = json!(nonce);
    worker["origin"] = origin;
    worker["bytes"] = trace["bytes"].take();
    worker["stages_ns"] = trace["stages_ns"].take();
    // The caller has already required a successful bounded reap and checked
    // the private scratch directory contains just the unchanged input.
    row["worker"] = worker;
    row.as_object_mut().unwrap().remove("evidence");
    Ok(())
}

fn digest(field: &Value) -> Result<blake3::Hash> {
    Ok(blake3::Hash::from_hex(
        field.as_str().ok_or("missing digest")?,
    )?)
}

fn nonce(field: &Value) -> Result<&str> {
    let text = field.as_str().ok_or("missing nonce")?;
    if text != format!("{:016x}", u64::from_str_radix(text, 16)?) {
        return Err("invalid nonce".into());
    }
    Ok(text)
}

fn check_native(row: &Value, expected: &Expected) -> Result<()> {
    let worker = &row["worker"];
    let native = &worker["origin"]["native"];
    let lang_nonce = nonce(&native["lang_nonce"])?;
    if u64::from_str_radix(lang_nonce, 16)? & 1 != 1
        || native["linked"] != true
        || native["nonce_in_objects"] != true
        || native["nonce_in_elf"] != true
        || native["target"] != gen1::SPARK_TARGET_TRIPLE
        || native["abi"] != gen1::DEBUG_ABI
        || native["runtime"] != "none"
        || native["cleanup_deadline_used"] != false
        || native["stdout_empty"] != true
        || native["abc_blake3"] != row["abc_blake3"]
    {
        return Err(format!("unverified native execution {native}").into());
    }
    for key in [
        "abc_blake3",
        "object_bundle_blake3",
        "link_receipt_blake3",
        "executable_blake3",
    ] {
        digest(&native[key])?;
        if worker["evidence"][key] != native[key] {
            return Err(format!("Worker receipt mismatch for {key}").into());
        }
    }
    let (status, transport) = match expected {
        Expected::Value(n, _) if *n > 255 => {
            (*n & 255, format!("MN-LANG-EXIT {lang_nonce} {n:08x}\n"))
        }
        Expected::Value(n, _) => (*n, String::new()),
        Expected::Trap(_, reason) => (70, format!("MN-LANG-TRAP {lang_nonce} {reason}\n")),
        Expected::Refused(_) => return Err("native execution on refusal".into()),
    };
    if native["status"] != status || native["transport"] != transport {
        return Err(format!("wrong ELF status or transport {native}").into());
    }
    Ok(())
}

// Validate both at acquisition and when consuming the archived JSON. Compare
// actual channel payloads independently of AV, including all 32 bits of 257.
pub(super) fn observation(row: &Value, case: &str) -> Result<CompileObservation> {
    let (source, expected) = fixture(case)?;
    let worker = &row["worker"];
    let origin = &worker["origin"];
    nonce(&worker["nonce"])?;
    let key = row["preparation_key"]
        .as_str()
        .ok_or("missing preparation key")?;
    blake3::Hash::from_hex(key.strip_prefix("exp1-").ok_or("not an experiment")?)?;
    if row["kind"] != "snapshot"
        || row["case"] != case
        || row["mode"] != "debug"
        || digest(&row["fingerprint"])? != gen1::compile_fingerprint()
        || digest(&origin["source_blake3"])? != blake3::hash(source.as_bytes())
        || origin["preparation_key"] != key
        || digest(&origin["compiler_blake3"])? != digest(&row["compiler_blake3"])?
        || digest(&origin["bridge_blake3"])? != digest(&row["bridge_blake3"])?
        || worker["bytes"] != row["bytes"]
    {
        return Err(format!("{case}: invalid snapshot identity or source").into());
    }
    digest(&row["worker_blake3"])?;
    let report = row["report"].as_str().ok_or("missing report")?;
    let positions = serde_json::from_value::<Vec<(usize, usize)>>(row["positions"].clone())?;
    let abc = serde_json::from_value::<Option<Vec<u8>>>(
        row.get("abc").ok_or("missing ABC field")?.clone(),
    )?;
    let len = abc.as_ref().map(|b| b.len() as u64);
    check_report(report.trim_end(), &expected, len)?;
    if positions != mode_diff::extract_positions(report) || row["bytes"]["abc"] != json!(len) {
        return Err(format!("{case}: wrong positions or ABC length").into());
    }
    if let Some(bytes) = &abc {
        let resources = &row["av_resources"];
        if digest(&row["abc_blake3"])? != blake3::hash(bytes)
            || resources["frames_remaining"] != 0
            || !matches!(resources["live_buffers"].as_u64(), None | Some(0))
        {
            return Err(format!("{case}: ABC bytes or AV resource mismatch").into());
        }
        check_native(row, &expected)?;
    }
    let channel: Option<i32> = serde_json::from_value(worker["channel"]["payload"].clone())?;
    let executed = match expected {
        Expected::Value(want, golden) => {
            let value = row["value"].as_i64().ok_or("missing AV value")?;
            let bytes = abc.as_ref().ok_or("missing ABC")?;
            if format!("{:x}", Sha256::digest(bytes)) != golden
                || value != i64::from(want)
                || !row["av_trap"].is_null()
                || row["outcome"] != "exit"
                || worker["kind"] != "exit"
                || worker["code"] != want
                || worker["channel"]["kind"] != "value"
                || worker["channel"]["observable"] != true
                || !worker["evidence"]["scalar_trap"].is_null()
                || channel != Some(want)
            {
                return Err(format!("{case}: wrong ABC, AV value or Worker channel").into());
            }
            ExecutedOutcome::Value(value)
        }
        Expected::Trap(av, native) => {
            let trap = row["av_trap"].as_str().ok_or("missing AV trap")?;
            if trap != av.code()
                || !row["value"].is_null()
                || row["outcome"] != "trap"
                || worker["kind"] != "exit"
                || worker["code"] != 70
                || worker["evidence"]["scalar_trap"] != json!({"native_reason":native})
                || worker["channel"]["kind"] != "value"
                || worker["channel"]["observable"] != true
                || channel != Some(70)
                || worker["stdout"] != json!([])
                || worker["stderr"] != json!([])
            {
                return Err(format!("{case}: wrong AV or Worker trap").into());
            }
            ExecutedOutcome::Trap(trap.into())
        }
        Expected::Refused(detail) => {
            if row["outcome"] != "refused"
                || worker["kind"] != "refused"
                || worker["report_head"] != detail
                || worker.get("channel").is_some()
                || origin.get("native").is_some()
                || !row["value"].is_null()
                || !row["abc_blake3"].is_null()
                || !row["av_trap"].is_null()
                || !row["av_resources"].is_null()
            {
                return Err(format!("{case}: incorrect refusal or unexpected product").into());
            }
            ExecutedOutcome::Refused {
                kind: worker["kind"].as_str().unwrap().into(),
                detail: report.trim_end().into(),
            }
        }
    };
    Ok(CompileObservation {
        report: report.into(),
        positions,
        abc,
        executed: Some(executed),
        exit_channel: channel,
        non_semantic: [("preparation_key".into(), key.into())].into(),
    })
}

fn control(
    original: &CompileObservation,
    field: &str,
    mutate: impl FnOnce(&mut CompileObservation),
) -> Result<()> {
    let mut changed = original.clone();
    mutate(&mut changed);
    match compare_compile_observations(original, &changed) {
        Err(findings) if findings.len() == 1 && findings[0].field == field => Ok(()),
        result => Err(format!("failed {field} mutation control: {result:?}").into()),
    }
}

pub(super) fn compare(left: &str, right: &str) -> Result<Value> {
    let read = |path| -> Result<[Value; 8]> { Ok(serde_json::from_slice(&fs::read(path)?)?) };
    let a = read(left)?;
    let x = read(right)?;
    for ((l, r), case) in a.iter().zip(&x).zip(CASES) {
        for (row, first) in [(l, &a[0]), (r, &x[0])] {
            for key in [
                "preparation_key",
                "compiler_blake3",
                "worker_blake3",
                "bridge_blake3",
            ] {
                if row[key] != first[key] {
                    return Err(format!("{case}: mixed preparation for {key}").into());
                }
            }
        }
        let baseline = observation(l, case)?;
        let candidate = observation(r, case)?;
        compare_compile_observations(&baseline, &candidate)
            .map_err(|findings| format!("{case}: {findings:?}"))?;
        if l["av_span"] != r["av_span"]
            || l["worker"]["channel"] != r["worker"]["channel"]
            || l["worker_blake3"] != r["worker_blake3"]
            || l["bridge_blake3"] != r["bridge_blake3"]
        {
            return Err(format!("{case}: inconsistent AV span, channel or tool").into());
        }
        match case {
            "missing_name" => control(&candidate, "positions", |o| o.positions[0].0 += 1)?,
            "14" => control(&candidate, "abc", |o| o.abc.as_mut().unwrap()[0] ^= 1)?,
            "257" => {
                control(&candidate, "executed", |o| {
                    o.executed = Some(ExecutedOutcome::Value(1))
                })?;
                control(&candidate, "exit_channel", |o| o.exit_channel = Some(1))?;
            }
            _ => {}
        }
    }
    Ok(json!({"cases":CASES.len(), "controls":["positions","abc","executed","exit_channel"]}))
}
